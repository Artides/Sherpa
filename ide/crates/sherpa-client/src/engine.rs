//! The engine's life seen from the IDE (plan 7.1): starting, connected, exited (with the tail of its errors), restarted on
//! the person's request. The IDE never restarts it on its own.

use std::sync::Arc;

use sherpa_protocol::Hello;

use crate::{Client, ClientError, Spawn};

/// One engine process and the connection to it.
pub struct Engine {
    spawn: Spawn,
    version: String,
    client: Arc<Client>,
    hello: Hello,
}

impl Engine {
    /// Starts the engine over standard streams and makes the handshake.
    pub async fn start(spawn: Spawn, version: &str) -> Result<Self, ClientError> {
        let client = Arc::new(Client::spawn(&spawn)?);
        let hello = client.hello(version, None).await?;
        Ok(Self { spawn, version: version.to_string(), client, hello })
    }

    pub fn client(&self) -> Arc<Client> {
        self.client.clone()
    }

    pub fn hello(&self) -> &Hello {
        &self.hello
    }

    /// Stops the engine if it still runs, and starts it again with the same settings.
    pub async fn restart(&mut self) -> Result<(), ClientError> {
        let _ = self.client.kill().await;
        let client = Arc::new(Client::spawn(&self.spawn)?);
        let hello = client.hello(&self.version, None).await?;
        self.client = client;
        self.hello = hello;
        Ok(())
    }
}
