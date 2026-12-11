use std::{
    collections::{hash_map::DefaultHasher, HashMap},
    hash::{Hash, Hasher},
};

use serde::{Deserialize, Serialize};

use crate::{error::EdaError, netlist::Netlist, SCHEMA_VERSION};

/// Power assumptions used to project a netlist into a thermal analysis input.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PowerModel {
    pub default_power_w: f64,
    pub overrides: HashMap<String, f64>,
}

impl Default for PowerModel {
    fn default() -> Self {
        Self {
            default_power_w: 0.0,
            overrides: HashMap::new(),
        }
    }
}

/// A placed component as seen by a thermal solver.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ThermalNode {
    pub reference: String,
    pub x: f64,
    pub y: f64,
    pub power_w: f64,
}

/// Derived, read-only projection consumed by thermal analysis adapters.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ThermalInput {
    pub schema_version: String,
    pub source: String,
    pub input_hash: u64,
    pub ambient_c: f64,
    pub nodes: Vec<ThermalNode>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ThermalSample {
    pub reference: String,
    pub x: f64,
    pub y: f64,
    pub temperature_c: f64,
}

/// Result of a thermal solve. Adapters are responsible for producing it;
/// core only owns the shape of the projection.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ThermalProfile {
    pub schema_version: String,
    pub source: String,
    pub input_hash: u64,
    pub ambient_c: f64,
    pub samples: Vec<ThermalSample>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CadFormat {
    Stl,
    Step,
}

/// Binary CAD artifact produced by a 3D exporter adapter.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CadArtifact {
    pub format: CadFormat,
    pub name: String,
    pub bytes: Vec<u8>,
}

/// Port implemented by thermal solver adapters (Python/FEM or simplified Rust).
pub trait ThermalSolver {
    fn id(&self) -> &'static str;
    fn solve(&self, input: &ThermalInput) -> Result<ThermalProfile, EdaError>;
}

/// Port implemented by 3D CAD exporter adapters.
pub trait CadExporter {
    fn id(&self) -> &'static str;
    fn export(&self, input: &ThermalInput) -> Result<CadArtifact, EdaError>;
}

fn hash_input(source: &str, ambient_c: f64, nodes: &[ThermalNode]) -> u64 {
    let mut hasher = DefaultHasher::new();
    source.hash(&mut hasher);
    ambient_c.to_bits().hash(&mut hasher);
    for node in nodes {
        node.reference.hash(&mut hasher);
        node.x.to_bits().hash(&mut hasher);
        node.y.to_bits().hash(&mut hasher);
        node.power_w.to_bits().hash(&mut hasher);
    }
    hasher.finish()
}

/// Projects a netlist into thermal analysis input. Components without a
/// designator or position cannot be placed and are reported as warnings.
pub fn project_thermal_input(
    netlist: &Netlist,
    model: &PowerModel,
    ambient_c: f64,
) -> ThermalInput {
    let mut nodes = Vec::new();
    let mut warnings = Vec::new();
    for component in &netlist.components {
        let Some(reference) = &component.reference else {
            continue;
        };
        let (Some(x), Some(y)) = (component.x, component.y) else {
            warnings.push(format!("component {reference} has no placement"));
            continue;
        };
        let power_w = model
            .overrides
            .get(reference)
            .copied()
            .unwrap_or(model.default_power_w);
        if power_w < 0.0 {
            warnings.push(format!("component {reference} has negative power"));
        }
        nodes.push(ThermalNode {
            reference: reference.clone(),
            x,
            y,
            power_w,
        });
    }
    nodes.sort_by(|a, b| a.reference.cmp(&b.reference));
    ThermalInput {
        schema_version: SCHEMA_VERSION.to_string(),
        source: netlist.source.clone(),
        input_hash: hash_input(&netlist.source, ambient_c, &nodes),
        ambient_c,
        nodes,
        warnings,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::netlist::{Netlist, NetlistComponent};

    fn netlist() -> Netlist {
        let mut netlist = Netlist::new("demo.eprj3");
        netlist.add_component(NetlistComponent {
            id: "c2".into(),
            reference: Some("U1".into()),
            x: Some(10.0),
            y: Some(20.0),
            pins: Vec::new(),
        });
        netlist.add_component(NetlistComponent {
            id: "c1".into(),
            reference: Some("R1".into()),
            x: Some(0.0),
            y: Some(0.0),
            pins: Vec::new(),
        });
        netlist.add_component(NetlistComponent {
            id: "c3".into(),
            reference: None,
            x: Some(5.0),
            y: Some(5.0),
            pins: Vec::new(),
        });
        netlist.add_component(NetlistComponent {
            id: "c4".into(),
            reference: Some("C1".into()),
            x: None,
            y: None,
            pins: Vec::new(),
        });
        netlist
    }

    #[test]
    fn projects_placed_components_with_power_overrides() {
        let model = PowerModel {
            default_power_w: 0.25,
            overrides: HashMap::from([("U1".to_string(), 1.5)]),
        };
        let input = project_thermal_input(&netlist(), &model, 25.0);
        assert_eq!(input.nodes.len(), 2);
        assert_eq!(input.nodes[0].reference, "R1");
        assert_eq!(input.nodes[0].power_w, 0.25);
        assert_eq!(input.nodes[1].reference, "U1");
        assert_eq!(input.nodes[1].power_w, 1.5);
        assert_eq!(input.warnings, vec!["component C1 has no placement"]);
        assert_eq!(input.schema_version, SCHEMA_VERSION);
    }

    #[test]
    fn input_hash_tracks_sources_and_power() {
        let model = PowerModel::default();
        let first = project_thermal_input(&netlist(), &model, 25.0);
        let repeated = project_thermal_input(&netlist(), &model, 25.0);
        let warmer = project_thermal_input(&netlist(), &model, 40.0);
        assert_eq!(first.input_hash, repeated.input_hash);
        assert_ne!(first.input_hash, warmer.input_hash);
    }

    #[test]
    fn thermal_profile_roundtrips() {
        let profile = ThermalProfile {
            schema_version: SCHEMA_VERSION.to_string(),
            source: "demo.eprj3".into(),
            input_hash: 42,
            ambient_c: 25.0,
            samples: vec![ThermalSample {
                reference: "R1".into(),
                x: 0.0,
                y: 0.0,
                temperature_c: 30.0,
            }],
            warnings: Vec::new(),
        };
        let encoded = serde_json::to_string(&profile).unwrap();
        let decoded: ThermalProfile = serde_json::from_str(&encoded).unwrap();
        assert_eq!(decoded, profile);
    }
}
