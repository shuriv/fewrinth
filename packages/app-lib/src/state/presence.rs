use super::FriendsSocket;

/// Long-running social integrations.
pub struct Presence {
    pub friends_socket: FriendsSocket,
}

impl Presence {
    pub(crate) fn init() -> crate::Result<Self> {
        Ok(Self {
            friends_socket: FriendsSocket::new(),
        })
    }
}
