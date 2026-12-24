//! The MQTT connection (Mosquitto, Home Assistant's broker): publishes [`ha::Message`]s and feeds
//! received commands to the app.

use std::sync::Arc;
use std::time::Duration;

use rumqttc::{AsyncClient, Event, EventLoop, LastWill, MqttOptions, Packet, QoS};

use crate::app::App;
use crate::ha::{self, Message, Publish, PublishError};

/// Pause after a connection error before trying again.
const RETRY: Duration = Duration::from_secs(5);
/// Messages queued while disconnected.
const QUEUE_CAPACITY: usize = 1000;

/// Broker address and credentials.
#[derive(Debug, Clone)]
pub struct Broker {
    pub host: String,
    pub port: u16,
    pub username: Option<String>,
    pub password: Option<String>,
}

pub struct Client(AsyncClient);

impl Publish for Client {
    fn publish(&self, message: Message) -> Result<(), PublishError> {
        self.0
            .try_publish(message.topic, QoS::AtLeastOnce, message.retain, message.payload)
            .map_err(|error| PublishError(error.to_string()))
    }
}

/// A client (queues until connected) and the event loop that [`run`] drives.
pub fn connect(broker: &Broker) -> (Arc<Client>, EventLoop) {
    let mut options = MqttOptions::new("gamekid-admin", &broker.host, broker.port);
    options.set_keep_alive(Duration::from_secs(30));
    options.set_last_will(LastWill::new(ha::STATUS_TOPIC, "offline", QoS::AtLeastOnce, true));
    if let Some(username) = &broker.username {
        options.set_credentials(username, broker.password.clone().unwrap_or_default());
    }
    let (client, event_loop) = AsyncClient::new(options, QUEUE_CAPACITY);
    (Arc::new(Client(client)), event_loop)
}

/// Drives the connection forever: on each connection, subscribes and announces (when Home
/// Assistant is enabled); hands received commands to the app.
pub async fn run(mut event_loop: EventLoop, client: Arc<Client>, app: Arc<App>, is_home_assistant: bool) {
    loop {
        match event_loop.poll().await {
            Ok(Event::Incoming(Packet::ConnAck(_))) => {
                tracing::info!("connected to MQTT");
                if !is_home_assistant {
                    continue;
                }
                let online = Message { topic: ha::STATUS_TOPIC.to_owned(), payload: "online".to_owned(), retain: true };
                if let Err(error) = client.publish(online) {
                    tracing::warn!("{error}");
                }
                for topic in ha::SUBSCRIPTIONS {
                    if let Err(error) = client.0.try_subscribe(topic, QoS::AtLeastOnce) {
                        tracing::warn!("MQTT subscribe failed: {error}");
                    }
                }
                app.announce();
            }
            Ok(Event::Incoming(Packet::Publish(publish))) => {
                if let Some(command) = ha::parse_command(&publish.topic, &publish.payload, publish.retain) {
                    app.handle_command(&command);
                }
            }
            Ok(_) => {}
            Err(error) => {
                tracing::warn!("MQTT: {error}");
                tokio::time::sleep(RETRY).await;
            }
        }
    }
}
