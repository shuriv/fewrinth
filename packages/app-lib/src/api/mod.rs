//! API for interacting with Theseus
pub mod analytics;
pub mod bisect;
pub mod cache;
pub mod crash_diagnostics;
pub mod curseforge;
pub mod debug_info;
pub mod fewrinth;
pub mod friends;
pub mod handler;
pub mod health;
pub mod instance;
pub mod jre;
pub mod logs;
pub mod metadata;
pub mod minecraft_auth;
pub mod minecraft_skins;
pub mod mr_auth;
pub mod onboarding_checklist;
pub mod pack;
pub mod process;
pub mod process_monitor;
pub mod reports;
pub mod server_address;
pub mod server_export;
pub mod settings;
pub mod snapshots;
pub mod tags;
pub mod upload;
pub mod users;
pub mod world_tools;
pub mod worlds;

pub mod data {
    pub use crate::state::{
        AppliedContentSetPatch, CacheBehaviour, CacheValueType,
        CachedSharedInstanceSummary, ContentFile, ContentItem,
        ContentItemOwner, ContentItemProject, ContentItemVersion,
        CreateInstance, Credentials, Dependency, DirectoryInfo, EditInstance,
        Hooks, IconBackground, IconConfig, InstanceInstallCandidate,
        InstanceInstallTarget, InstanceLaunchOverridesPatch, InstanceLink,
        InstanceMetadata, InstanceSyncedOption, InstanceSyncedOptions,
        InstanceTabVisibility, JavaVersion, LinkedModpackInfo, MemorySettings,
        ModLoader, ModrinthCredentials, OnboardingChecklist, Organization,
        OwnerType, ProcessMetadata, Project, ProjectType, ProjectV3,
        SandboxMode, SandboxOverrides, SandboxSettings, SearchResult,
        SearchResults, SearchResultsV3, Settings, SharedInstanceAttachment,
        SharedInstanceRole, TeamMember, Theme, User, UserFriend, Version,
        WindowSize,
    };
    pub use ariadne::users::UserStatus;
    pub use modrinth_content_management::{
        ContentType, ResolutionPreferences, ResolveContentPlan,
        ResolveContentRequest,
    };
}

pub mod prelude {
    pub use crate::{
        State,
        data::*,
        event::CommandPayload,
        install, instance, jre, metadata, minecraft_auth, mr_auth,
        onboarding_checklist, pack, process, settings,
        state::{ReleaseChannel, db_backup::app_db_backup_dir},
        util::{
            io::{IOError, canonicalize},
            network::{is_network_metered, tcp_listen_any_loopback},
        },
    };
}
