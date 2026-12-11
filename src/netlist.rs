use serde::{Deserialize, Serialize};

use crate::SCHEMA_VERSION;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NetlistComponent {
    pub id: String,
    pub reference: Option<String>,
    pub x: Option<f64>,
    pub y: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NetlistNet {
    pub name: String,
    pub labels: Vec<String>,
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
        });
    }

    pub fn warn(&mut self, message: impl Into<String>) {
        self.warnings.push(message.into());
    }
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
}
