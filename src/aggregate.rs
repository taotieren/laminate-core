use std::collections::{HashMap, HashSet};

use crate::{
    domain::{ComponentId, NetId},
    error::EdaError,
};

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct DocumentId(pub String);

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PinRef {
    pub component: ComponentId,
    pub pin: String,
}

#[derive(Debug, Clone)]
pub struct Net {
    id: NetId,
    name: String,
    pins: Vec<PinRef>,
}

impl Net {
    pub fn new(id: NetId, name: impl Into<String>) -> Result<Self, EdaError> {
        let name = name.into();
        if name.trim().is_empty() {
            return Err(EdaError::EmptyName("net"));
        }
        Ok(Self {
            id,
            name,
            pins: Vec::new(),
        })
    }

    pub fn id(&self) -> &NetId {
        &self.id
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn pins(&self) -> &[PinRef] {
        &self.pins
    }

    fn connect(&mut self, pin: PinRef) {
        self.pins.push(pin);
    }
}

#[derive(Debug, Clone)]
pub struct ComponentInstance {
    id: ComponentId,
    reference: String,
    footprint: Option<String>,
}

impl ComponentInstance {
    pub fn new(
        id: ComponentId,
        reference: impl Into<String>,
        footprint: Option<String>,
    ) -> Result<Self, EdaError> {
        let reference = reference.into();
        if reference.trim().is_empty() {
            return Err(EdaError::EmptyName("component reference"));
        }
        Ok(Self {
            id,
            reference,
            footprint,
        })
    }

    pub fn id(&self) -> &ComponentId {
        &self.id
    }

    pub fn reference(&self) -> &str {
        &self.reference
    }

    pub fn footprint(&self) -> Option<&str> {
        self.footprint.as_deref()
    }
}

#[derive(Debug, Clone)]
pub struct SchematicSheet {
    id: DocumentId,
    title: String,
    components: Vec<ComponentId>,
}

impl SchematicSheet {
    pub fn new(id: DocumentId, title: impl Into<String>) -> Result<Self, EdaError> {
        let title = title.into();
        if title.trim().is_empty() {
            return Err(EdaError::EmptyName("sheet title"));
        }
        Ok(Self {
            id,
            title,
            components: Vec::new(),
        })
    }

    pub fn id(&self) -> &DocumentId {
        &self.id
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    pub fn components(&self) -> &[ComponentId] {
        &self.components
    }

    fn add_component(&mut self, id: ComponentId) {
        self.components.push(id);
    }
}

#[derive(Debug, Clone)]
pub struct Project {
    name: String,
    sheets: HashMap<DocumentId, SchematicSheet>,
    components: HashMap<ComponentId, ComponentInstance>,
    nets: HashMap<NetId, Net>,
    pin_membership: HashMap<PinRef, NetId>,
    used_references: HashSet<String>,
}

impl Project {
    pub fn new(name: impl Into<String>) -> Result<Self, EdaError> {
        let name = name.into();
        if name.trim().is_empty() {
            return Err(EdaError::EmptyName("project"));
        }
        Ok(Self {
            name,
            sheets: HashMap::new(),
            components: HashMap::new(),
            nets: HashMap::new(),
            pin_membership: HashMap::new(),
            used_references: HashSet::new(),
        })
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn sheet_count(&self) -> usize {
        self.sheets.len()
    }

    pub fn component_count(&self) -> usize {
        self.components.len()
    }

    pub fn net_count(&self) -> usize {
        self.nets.len()
    }

    pub fn add_sheet(&mut self, sheet: SchematicSheet) -> Result<(), EdaError> {
        if self.sheets.contains_key(sheet.id()) {
            return Err(EdaError::DuplicateDocument(sheet.id().0.clone()));
        }
        self.sheets.insert(sheet.id().clone(), sheet);
        Ok(())
    }

    pub fn add_component(
        &mut self,
        component: ComponentInstance,
        sheet_id: &DocumentId,
    ) -> Result<(), EdaError> {
        if self.components.contains_key(component.id()) {
            return Err(EdaError::DuplicateComponent(component.id().0.clone()));
        }
        if !self.used_references.insert(component.reference().to_string()) {
            return Err(EdaError::DuplicateReference(component.reference().to_string()));
        }
        let sheet = self
            .sheets
            .get_mut(sheet_id)
            .ok_or_else(|| EdaError::UnknownDocument(sheet_id.0.clone()))?;
        sheet.add_component(component.id().clone());
        self.components.insert(component.id().clone(), component);
        Ok(())
    }

    pub fn add_net(&mut self, net: Net) -> Result<(), EdaError> {
        if self.nets.contains_key(net.id()) {
            return Err(EdaError::DuplicateNet(net.id().0.clone()));
        }
        self.nets.insert(net.id().clone(), net);
        Ok(())
    }

    pub fn connect_pin(&mut self, net_id: &NetId, pin: PinRef) -> Result<(), EdaError> {
        if !self.components.contains_key(&pin.component) {
            return Err(EdaError::UnknownComponent(pin.component.0.clone()));
        }
        if let Some(existing) = self.pin_membership.get(&pin) {
            return Err(EdaError::PinAlreadyConnected {
                pin: format!("{}:{}", pin.component.0, pin.pin),
                net: existing.0.clone(),
            });
        }
        let net = self
            .nets
            .get_mut(net_id)
            .ok_or_else(|| EdaError::UnknownNet(net_id.0.clone()))?;
        net.connect(pin.clone());
        self.pin_membership.insert(pin, net_id.clone());
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project() -> Project {
        Project::new("demo").unwrap()
    }

    #[test]
    fn rejects_duplicate_sheet() {
        let mut p = project();
        let id = DocumentId("root".into());
        p.add_sheet(SchematicSheet::new(id.clone(), "Root").unwrap())
            .unwrap();
        assert!(matches!(
            p.add_sheet(SchematicSheet::new(id, "Root again").unwrap()),
            Err(EdaError::DuplicateDocument(_))
        ));
    }

    #[test]
    fn rejects_duplicate_reference() {
        let mut p = project();
        let sheet = DocumentId("root".into());
        p.add_sheet(SchematicSheet::new(sheet.clone(), "Root").unwrap())
            .unwrap();
        p.add_component(
            ComponentInstance::new(ComponentId("c1".into()), "R1", None).unwrap(),
            &sheet,
        )
        .unwrap();
        assert!(matches!(
            p.add_component(
                ComponentInstance::new(ComponentId("c2".into()), "R1", None).unwrap(),
                &sheet,
            ),
            Err(EdaError::DuplicateReference(_))
        ));
    }

    #[test]
    fn pin_cannot_belong_to_two_nets() {
        let mut p = project();
        let sheet = DocumentId("root".into());
        p.add_sheet(SchematicSheet::new(sheet.clone(), "Root").unwrap())
            .unwrap();
        p.add_component(
            ComponentInstance::new(ComponentId("u1".into()), "U1", None).unwrap(),
            &sheet,
        )
        .unwrap();
        p.add_net(Net::new(NetId("gnd".into()), "GND").unwrap())
            .unwrap();
        p.add_net(Net::new(NetId("vcc".into()), "VCC").unwrap())
            .unwrap();
        let pin = PinRef {
            component: ComponentId("u1".into()),
            pin: "1".into(),
        };
        p.connect_pin(&NetId("gnd".into()), pin.clone()).unwrap();
        assert!(matches!(
            p.connect_pin(&NetId("vcc".into()), pin),
            Err(EdaError::PinAlreadyConnected { .. })
        ));
    }
}
