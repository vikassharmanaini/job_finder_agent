#[derive(Clone, Default)]
pub enum DialogueState {
    #[default]
    Idle,
    AwaitingResume,
    AwaitingProfileConfirm {
        profile_json: String,
        raw_excerpt: String,
    },
    AwaitingLocations,
}
