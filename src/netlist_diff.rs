use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::{error::EdaError, netlist::Netlist, SCHEMA_VERSION};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PinMismatch {
    pub reference: String,
    pub pin: String,
    pub schematic_net: Option<String>,
    pub pcb_net: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NetDifference {
    pub name: String,
    pub only_in_schematic: Vec<String>,
    pub only_in_pcb: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NetlistDiff {
    pub schema_version: String,
    pub schematic: String,
    pub pcb: String,
    pub missing_in_pcb: Vec<String>,
    pub missing_in_schematic: Vec<String>,
    pub mismatched_pins: Vec<PinMismatch>,
    pub accepted_pin_swaps: Vec<String>,
    pub net_differences: Vec<NetDifference>,
    pub warnings: Vec<String>,
}

type PinKey = (String, String);

fn designator_prefix(reference: &str) -> &str {
    let end = reference
        .find(|c: char| !c.is_ascii_alphabetic())
        .unwrap_or(reference.len());
    &reference[..end]
}

fn is_unpolar(reference: &str) -> bool {
    matches!(
        designator_prefix(reference).to_ascii_uppercase().as_str(),
        "R" | "C" | "L" | "FB"
    )
}

fn detect_pin_swaps(
    sch_pins: &HashMap<PinKey, String>,
    pcb_pins: &HashMap<PinKey, String>,
) -> (HashSet<PinKey>, Vec<String>) {
    let references: HashSet<String> = sch_pins
        .keys()
        .chain(pcb_pins.keys())
        .map(|(reference, _)| reference.clone())
        .collect();
    let mut swapped_pins = HashSet::new();
    let mut swapped_references = Vec::new();
    for reference in references {
        if !is_unpolar(&reference) {
            continue;
        }
        let sch: Vec<(&PinKey, &String)> = sch_pins
            .iter()
            .filter(|((ref_, _), _)| ref_ == &reference)
            .collect();
        let pcb: Vec<(&PinKey, &String)> = pcb_pins
            .iter()
            .filter(|((ref_, _), _)| ref_ == &reference)
            .collect();
        if sch.len() != 2 || pcb.len() != 2 {
            continue;
        }
        let sch_nums: HashSet<&String> = sch.iter().map(|((_, pin), _)| pin).collect();
        let pcb_nums: HashSet<&String> = pcb.iter().map(|((_, pin), _)| pin).collect();
        if sch_nums != pcb_nums {
            continue;
        }
        let sch_a = sch[0];
        let sch_b = sch[1];
        let pcb_a = pcb
            .iter()
            .find(|((_, pin), _)| pin.as_str() == sch_a.0.1.as_str())
            .unwrap();
        let pcb_b = pcb
            .iter()
            .find(|((_, pin), _)| pin.as_str() == sch_b.0.1.as_str())
            .unwrap();
        if sch_a.1 == pcb_b.1 && sch_b.1 == pcb_a.1 && sch_a.1 != sch_b.1 {
            swapped_pins.insert(sch_a.0.clone());
            swapped_pins.insert(sch_b.0.clone());
            swapped_references.push(reference);
        }
    }
    swapped_references.sort();
    (swapped_pins, swapped_references)
}

fn reference_index(netlist: &Netlist) -> Result<HashMap<String, String>, EdaError> {
    let mut references = HashMap::new();
    for component in &netlist.components {
        let Some(reference) = &component.reference else {
            continue;
        };
        if reference.trim().is_empty() {
            continue;
        }
        if references.insert(reference.clone(), component.id.clone()).is_some() {
            return Err(EdaError::DuplicateReference(reference.clone()));
        }
    }
    Ok(references)
}

fn pin_members(
    netlist: &Netlist,
    id_to_reference: &HashMap<String, String>,
) -> HashMap<PinKey, String> {
    let mut members = HashMap::new();
    for net in &netlist.nets {
        for pin in &net.pins {
            let Some(reference) = id_to_reference.get(&pin.component) else {
                continue;
            };
            members.insert(
                (reference.clone(), pin.pin.clone()),
                net.name.clone(),
            );
        }
    }
    members
}

fn net_members(
    netlist: &Netlist,
    id_to_reference: &HashMap<String, String>,
    excluded_references: &HashSet<String>,
) -> HashMap<String, HashSet<String>> {
    let mut nets: HashMap<String, HashSet<String>> = HashMap::new();
    for net in &netlist.nets {
        let members = nets.entry(net.name.clone()).or_default();
        for pin in &net.pins {
            if let Some(reference) = id_to_reference.get(&pin.component) {
                if excluded_references.contains(reference) {
                    continue;
                }
                members.insert(format!("{}:{}", reference, pin.pin));
            }
        }
    }
    nets
}

/// Compares schematic and PCB netlists by designator and pin number. Component
/// UUIDs differ between the two domains, so references are the correlation key.
pub fn diff_netlists(schematic: &Netlist, pcb: &Netlist) -> Result<NetlistDiff, EdaError> {
    let sch_refs = reference_index(schematic)?;
    let pcb_refs = reference_index(pcb)?;

    let mut sch_id_to_ref: HashMap<String, String> = HashMap::new();
    for (reference, id) in &sch_refs {
        sch_id_to_ref.insert(id.clone(), reference.clone());
    }
    let mut pcb_id_to_ref: HashMap<String, String> = HashMap::new();
    for (reference, id) in &pcb_refs {
        pcb_id_to_ref.insert(id.clone(), reference.clone());
    }

    let mut missing_in_pcb: Vec<String> = sch_refs
        .keys()
        .filter(|reference| !pcb_refs.contains_key(*reference))
        .cloned()
        .collect();
    missing_in_pcb.sort();
    let mut missing_in_schematic: Vec<String> = pcb_refs
        .keys()
        .filter(|reference| !sch_refs.contains_key(*reference))
        .cloned()
        .collect();
    missing_in_schematic.sort();

    let sch_pins = pin_members(schematic, &sch_id_to_ref);
    let pcb_pins = pin_members(pcb, &pcb_id_to_ref);
    let (swapped_pins, accepted_pin_swaps) = detect_pin_swaps(&sch_pins, &pcb_pins);
    let excluded_references: HashSet<String> = accepted_pin_swaps.iter().cloned().collect();
    let all_pins: HashSet<PinKey> = sch_pins.keys().chain(pcb_pins.keys()).cloned().collect();
    let mut mismatched_pins = Vec::new();
    for (reference, pin) in all_pins {
        if swapped_pins.contains(&(reference.clone(), pin.clone())) {
            continue;
        }
        let schematic_net = sch_pins.get(&(reference.clone(), pin.clone())).cloned();
        let pcb_net = pcb_pins.get(&(reference.clone(), pin.clone())).cloned();
        if schematic_net.is_some() && pcb_net.is_some() && schematic_net != pcb_net {
            mismatched_pins.push(PinMismatch {
                reference,
                pin,
                schematic_net,
                pcb_net,
            });
        }
    }
    mismatched_pins.sort_by(|a, b| {
        a.reference
            .cmp(&b.reference)
            .then_with(|| a.pin.cmp(&b.pin))
    });

    let sch_nets = net_members(schematic, &sch_id_to_ref, &excluded_references);
    let pcb_nets = net_members(pcb, &pcb_id_to_ref, &excluded_references);
    let mut net_differences = Vec::new();
    for name in sch_nets.keys().chain(pcb_nets.keys()).collect::<HashSet<_>>() {
        let sch_members = sch_nets.get(name).cloned().unwrap_or_default();
        let pcb_members = pcb_nets.get(name).cloned().unwrap_or_default();
        let mut only_in_schematic: Vec<String> = sch_members.difference(&pcb_members).cloned().collect();
        let mut only_in_pcb: Vec<String> = pcb_members.difference(&sch_members).cloned().collect();
        if only_in_schematic.is_empty() && only_in_pcb.is_empty() {
            continue;
        }
        only_in_schematic.sort();
        only_in_pcb.sort();
        net_differences.push(NetDifference {
            name: name.clone(),
            only_in_schematic,
            only_in_pcb,
        });
    }
    net_differences.sort_by(|a, b| a.name.cmp(&b.name));

    let unnamed_schematic = schematic.components.iter().filter(|c| c.reference.is_none()).count();
    let unnamed_pcb = pcb.components.iter().filter(|c| c.reference.is_none()).count();
    let mut warnings = Vec::new();
    if unnamed_schematic > 0 {
        warnings.push(format!(
            "ignored {unnamed_schematic} schematic components without designator"
        ));
    }
    if unnamed_pcb > 0 {
        warnings.push(format!(
            "ignored {unnamed_pcb} PCB components without designator"
        ));
    }

    Ok(NetlistDiff {
        schema_version: SCHEMA_VERSION.to_string(),
        schematic: schematic.source.clone(),
        pcb: pcb.source.clone(),
        missing_in_pcb,
        missing_in_schematic,
        mismatched_pins,
        accepted_pin_swaps,
        net_differences,
        warnings,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::netlist::{NetlistComponent, NetlistPinDef, NetlistPinRef};

    fn component(id: &str, reference: Option<&str>, pins: &[&str]) -> NetlistComponent {
        NetlistComponent {
            id: id.into(),
            reference: reference.map(str::to_string),
            x: None,
            y: None,
            pins: pins
                .iter()
                .map(|pin| NetlistPinDef {
                    number: (*pin).into(),
                    x: None,
                    y: None,
                })
                .collect(),
        }
    }

    fn netlist(source: &str, components: Vec<NetlistComponent>, nets: &[(&str, &[(&str, &str)])]) -> Netlist {
        let mut netlist = Netlist::new(source);
        for component in components {
            netlist.add_component(component);
        }
        for (name, pins) in nets {
            netlist.add_net(*name);
            for (component, pin) in *pins {
                netlist
                    .connect_pin(
                        name,
                        NetlistPinRef {
                            component: (*component).into(),
                            pin: (*pin).into(),
                        },
                    )
                    .unwrap();
            }
        }
        netlist
    }

    #[test]
    fn identical_netlists_have_no_differences() {
        let schematic = netlist(
            "sch",
            vec![component("a", Some("R1"), &["1", "2"])],
            &[("GND", &[("a", "1")]), ("VCC", &[("a", "2")])],
        );
        let pcb = netlist(
            "pcb",
            vec![component("b", Some("R1"), &["1", "2"])],
            &[("GND", &[("b", "1")]), ("VCC", &[("b", "2")])],
        );
        let diff = diff_netlists(&schematic, &pcb).unwrap();
        assert!(diff.missing_in_pcb.is_empty());
        assert!(diff.missing_in_schematic.is_empty());
        assert!(diff.mismatched_pins.is_empty());
        assert!(diff.net_differences.is_empty());
    }

    #[test]
    fn detects_missing_component() {
        let schematic = netlist("sch", vec![component("a", Some("R1"), &["1"])], &[]);
        let pcb = netlist("pcb", vec![component("b", Some("C1"), &["1"])], &[]);
        let diff = diff_netlists(&schematic, &pcb).unwrap();
        assert_eq!(diff.missing_in_pcb, vec!["R1"]);
        assert_eq!(diff.missing_in_schematic, vec!["C1"]);
    }

    #[test]
    fn detects_pin_on_different_nets() {
        let schematic = netlist(
            "sch",
            vec![component("a", Some("R1"), &["1"])],
            &[("GND", &[("a", "1")])],
        );
        let pcb = netlist(
            "pcb",
            vec![component("b", Some("R1"), &["1"])],
            &[("VCC", &[("b", "1")])],
        );
        let diff = diff_netlists(&schematic, &pcb).unwrap();
        assert_eq!(diff.mismatched_pins.len(), 1);
        assert_eq!(diff.mismatched_pins[0].reference, "R1");
        assert_eq!(diff.mismatched_pins[0].schematic_net.as_deref(), Some("GND"));
        assert_eq!(diff.mismatched_pins[0].pcb_net.as_deref(), Some("VCC"));
    }

    #[test]
    fn detects_net_membership_difference() {
        let schematic = netlist(
            "sch",
            vec![
                component("a", Some("R1"), &["1"]),
                component("c", Some("R2"), &["1"]),
            ],
            &[("GND", &[("a", "1")]), ("VCC", &[("c", "1")])],
        );
        let pcb = netlist(
            "pcb",
            vec![
                component("b", Some("R1"), &["1"]),
                component("d", Some("R2"), &["1"]),
            ],
            &[("GND", &[("b", "1"), ("d", "1")]), ("VCC", &[])],
        );
        let diff = diff_netlists(&schematic, &pcb).unwrap();
        let gnd = diff.net_differences.iter().find(|item| item.name == "GND").unwrap();
        assert_eq!(gnd.only_in_pcb, vec!["R2:1"]);
        assert!(gnd.only_in_schematic.is_empty());
    }

    #[test]
    fn ignores_unnamed_components() {
        let schematic = netlist(
            "sch",
            vec![component("a", None, &["1"]), component("c", Some("R1"), &["1"])],
            &[("VCC", &[("a", "1"), ("c", "1")])],
        );
        let pcb = netlist(
            "pcb",
            vec![component("b", Some("R1"), &["1"])],
            &[("VCC", &[("b", "1")])],
        );
        let diff = diff_netlists(&schematic, &pcb).unwrap();
        assert!(diff.missing_in_pcb.is_empty());
        assert!(diff.mismatched_pins.is_empty());
        assert!(diff.net_differences.is_empty());
        assert_eq!(diff.warnings.len(), 1);
    }

    #[test]
    fn accepts_swapped_pins_for_unpolar_component() {
        let schematic = netlist(
            "sch",
            vec![component("a", Some("R1"), &["1", "2"])],
            &[("GND", &[("a", "1")]), ("VCC", &[("a", "2")])],
        );
        let pcb = netlist(
            "pcb",
            vec![component("b", Some("R1"), &["1", "2"])],
            &[("GND", &[("b", "2")]), ("VCC", &[("b", "1")])],
        );
        let diff = diff_netlists(&schematic, &pcb).unwrap();
        assert_eq!(diff.accepted_pin_swaps, vec!["R1"]);
        assert!(diff.mismatched_pins.is_empty());
        assert!(diff.net_differences.is_empty());
    }

    #[test]
    fn reports_swapped_pins_for_polar_component() {
        let schematic = netlist(
            "sch",
            vec![component("a", Some("D1"), &["1", "2"])],
            &[("GND", &[("a", "1")]), ("VCC", &[("a", "2")])],
        );
        let pcb = netlist(
            "pcb",
            vec![component("b", Some("D1"), &["1", "2"])],
            &[("GND", &[("b", "2")]), ("VCC", &[("b", "1")])],
        );
        let diff = diff_netlists(&schematic, &pcb).unwrap();
        assert!(diff.accepted_pin_swaps.is_empty());
        assert_eq!(diff.mismatched_pins.len(), 2);
    }

    #[test]
    fn reports_partial_mismatch_as_error() {
        let schematic = netlist(
            "sch",
            vec![component("a", Some("R1"), &["1", "2"])],
            &[("GND", &[("a", "1")]), ("SIG", &[("a", "2")])],
        );
        let pcb = netlist(
            "pcb",
            vec![component("b", Some("R1"), &["1", "2"])],
            &[("GND", &[("b", "2")]), ("VCC", &[("b", "1")])],
        );
        let diff = diff_netlists(&schematic, &pcb).unwrap();
        assert!(diff.accepted_pin_swaps.is_empty());
        assert_eq!(diff.mismatched_pins.len(), 2);
    }
}
