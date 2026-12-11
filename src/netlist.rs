use serde::{Deserialize, Serialize};

use crate::{
    aggregate::{ComponentInstance, DocumentId, Net, PinRef, Project, SchematicSheet},
    domain::{ComponentId, NetId},
    error::EdaError,
    SCHEMA_VERSION,
};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NetlistPinDef {
    pub number: String,
    pub x: Option<f64>,
    pub y: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NetlistComponent {
    pub id: String,
    pub reference: Option<String>,
    pub x: Option<f64>,
    pub y: Option<f64>,
    #[serde(default)]
    pub pins: Vec<NetlistPinDef>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct NetlistPinRef {
    pub component: String,
    pub pin: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NetlistNet {
    pub name: String,
    pub labels: Vec<String>,
    #[serde(default)]
    pub pins: Vec<NetlistPinRef>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Netlist {
    pub schema_version: String,
    pub source: String,
    pub components: Vec<NetlistComponent>,
    pub nets: Vec<NetlistNet>,
    pub warnings: Vec<String>,
}

impl Netlist {
    pub fn new(source: impl Into<String>) -> Self {
        Self {
            schema_version: SCHEMA_VERSION.to_string(),
            source: source.into(),
            components: Vec::new(),
            nets: Vec::new(),
            warnings: Vec::new(),
        }
    }

    pub fn add_component(&mut self, component: NetlistComponent) {
        self.components.push(component);
    }

    pub fn add_net(&mut self, name: impl Into<String>) {
        let name = name.into();
        if name.trim().is_empty() {
            return;
        }
        if let Some(net) = self.nets.iter_mut().find(|net| net.name == name) {
            net.labels.push(name.clone());
            return;
        }
        self.nets.push(NetlistNet {
            name,
            labels: Vec::new(),
            pins: Vec::new(),
        });
    }

    pub fn connect_pin(&mut self, net_name: &str, pin: NetlistPinRef) -> Result<(), EdaError> {
        for net in &self.nets {
            if net.pins.iter().any(|existing| existing == &pin) {
                return Err(EdaError::PinAlreadyConnected {
                    pin: format!("{}:{}", pin.component, pin.pin),
                    net: net.name.clone(),
                });
            }
        }
        let net = self
            .nets
            .iter_mut()
            .find(|net| net.name == net_name)
            .ok_or_else(|| EdaError::UnknownNet(net_name.to_string()))?;
        net.pins.push(pin);
        Ok(())
    }

    pub fn warn(&mut self, message: impl Into<String>) {
        self.warnings.push(message.into());
    }
}

/// Rebuilds the domain aggregate from a netlist projection so that the same
/// invariants (unique references, exclusive pin membership) are enforced.
pub fn validate_netlist(netlist: &Netlist) -> Result<(), EdaError> {
    let mut project = Project::new(&netlist.source)?;
    let sheet_id = DocumentId("netlist".into());
    project.add_sheet(SchematicSheet::new(sheet_id.clone(), "Netlist")?)?;

    for component in &netlist.components {
        let reference = component
            .reference
            .clone()
            .unwrap_or_else(|| component.id.clone());
        project.add_component(
            ComponentInstance::new(ComponentId(component.id.clone()), reference, None)?,
            &sheet_id,
        )?;
    }

    for net in &netlist.nets {
        project.add_net(Net::new(NetId(net.name.clone()), net.name.clone())?)?;
    }

    for net in &netlist.nets {
        for pin in &net.pins {
            project.connect_pin(
                &NetId(net.name.clone()),
                PinRef {
                    component: ComponentId(pin.component.clone()),
                    pin: pin.pin.clone(),
                },
            )?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn net_names_are_deduplicated() {
        let mut netlist = Netlist::new("test");
        netlist.add_net("GND");
        netlist.add_net("GND");
        netlist.add_net("");
        assert_eq!(netlist.nets.len(), 1);
        assert_eq!(netlist.nets[0].name, "GND");
    }

    #[test]
    fn pin_cannot_join_two_nets() {
        let mut netlist = Netlist::new("test");
        netlist.add_net("GND");
        netlist.add_net("VCC");
        let pin = NetlistPinRef {
            component: "u1".into(),
            pin: "1".into(),
        };
        netlist.connect_pin("GND", pin.clone()).unwrap();
        assert!(matches!(
            netlist.connect_pin("VCC", pin),
            Err(EdaError::PinAlreadyConnected { .. })
        ));
    }

    #[test]
    fn validation_rejects_duplicate_reference() {
        let mut netlist = Netlist::new("test");
        netlist.add_component(NetlistComponent {
            id: "c1".into(),
            reference: Some("R1".into()),
            x: None,
            y: None,
            pins: Vec::new(),
        });
        netlist.add_component(NetlistComponent {
            id: "c2".into(),
            reference: Some("R1".into()),
            x: None,
            y: None,
            pins: Vec::new(),
        });
        assert!(matches!(
            validate_netlist(&netlist),
            Err(EdaError::DuplicateReference(_))
        ));
    }

    #[test]
    fn validation_accepts_connected_netlist() {
        let mut netlist = Netlist::new("test");
        netlist.add_component(NetlistComponent {
            id: "r1".into(),
            reference: Some("R1".into()),
            x: None,
            y: None,
            pins: vec![NetlistPinDef {
                number: "1".into(),
                x: Some(0.0),
                y: Some(0.0),
            }],
        });
        netlist.add_net("VCC");
        netlist
            .connect_pin(
                "VCC",
                NetlistPinRef {
                    component: "r1".into(),
                    pin: "1".into(),
                },
            )
            .unwrap();
        assert!(validate_netlist(&netlist).is_ok());
    }
}
