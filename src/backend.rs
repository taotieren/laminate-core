use crate::command::{CommandEnvelope, CommandResult};
use crate::error::EdaError;

pub trait EdaBackend {
    fn id(&self) -> &'static str;
    fn health(&self) -> Result<(), EdaError>;
    fn execute(&self, req: &CommandEnvelope) -> Result<CommandResult, EdaError>;
}
