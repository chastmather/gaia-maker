use crate::reporting::achievement::Achievement;
use crate::sim::resources::Resources;
use crate::world::Planet;

use base64::Engine;
use bevy::platform::collections::HashSet;
use bevy::prelude::*;
use num_traits::FromPrimitive;

use crate::{GameState, audio::SoundEffectPlayer};

#[derive(Debug, Resource, Deref)]
pub struct UnlockedAchievements(HashSet<Achievement>);

/// Achievement tracker fn writes to this when achievement is unlocked
#[derive(Debug, Resource)]
pub struct AchievementNotification {
    pub achievement: Achievement,
    timer: Timer,
}

impl AchievementNotification {
    fn new(achievement: Achievement) -> Self {
        Self {
            timer: Timer::from_seconds(ACHIEVEMENT_NOTIFICATION_DURATION, TimerMode::Once),
            achievement,
        }
    }
}

const ACHIEVEMENT_FILE_NAME: &str = "saves/achievements";

// Historical location, kept readable so existing unlocks survive the spelling fix.
const LEGACY_ACHIEVEMENT_FILE_NAME: &str = "saves/achivements";

const CHECK_ACHIEVEMENT_INTERVAL_CYCLES: u64 = 10;

const ACHIEVEMENT_NOTIFICATION_DURATION: f32 = 5.0; //seconds

#[derive(Debug)]
pub struct AchievementPlugin;

impl Plugin for AchievementPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnExit(GameState::AssetLoading), load_unlocked_achievement)
            // .add_systems(
            //     FixedUpdate,
            //     check_periodic.run_if(in_state(GameState::InGame)),
            // )
            ;
    }
}

fn load_unlocked_achievement(mut command: Commands) {
    let mut achievements = HashSet::default();

    match crate::platform::read_data_file(ACHIEVEMENT_FILE_NAME)
        .or_else(|_| crate::platform::read_data_file(LEGACY_ACHIEVEMENT_FILE_NAME))
        .and_then(|data| {
            base64::prelude::BASE64_STANDARD
                .decode(data)
                .context("invalid achievement data")
        })
        .and_then(|data| {
            rmp_serde::from_slice::<Vec<u16>>(&data).context("deserialize achievement data")
        }) {
        Ok(achievement_data) => {
            for achievement_number in achievement_data {
                if let Some(achievement) = Achievement::from_u16(achievement_number) {
                    achievements.insert(achievement);
                } else {
                    log::warn!("unknown achievement in file: {}", achievement_number);
                }
            }
        }
        Err(e) => {
            log::warn!("cannot load achievement data: {:?}", e);
        }
    }
    command.insert_resource(UnlockedAchievements(achievements));
}

trait Achievements: Event {
    fn check_periodic(
        on: On<Self>,

        mut achievement_notification: If<ResMut<AchievementNotification>>,
        planet: Res<Planet>,
        res: Res<Resources>,
        mut unlocked_achievements: ResMut<UnlockedAchievements>,
        civs: Res<crate::sim::civilization::civ::Civs>,
        mut se_player: SoundEffectPlayer,
        time: Res<Time<Real>>,
        mut cmd: Commands,
    ) {
        if achievement_notification.timer.tick(time.delta()).is_finished() {
            cmd.remove_resource::<AchievementNotification>();
        }

        // for new_achievement in sim.new_achievements.drain() {
        //     if unlocked_achievements.0.contains(&new_achievement) {
        //         continue;
        //     }

        //     log::info!("get achievement {:?}", new_achievement);
        //     unlocked_achievements.0.insert(new_achievement);
        //     achievement_notification.achievement = Some(new_achievement);

        //     crate::platform::client::send_request(
        //         crate::platform::client::Request::UnlockAchievement(new_achievement),
        //     );
        // }

        // if unlocked {
        //     if !crate::platform::client::running_as_client() {
        //         se_player.play("achievement");
        //     }

        //     let list: Vec<u16> = unlocked_achievements
        //         .0
        //         .iter()
        //         .map(|achievement| *achievement as u16)
        //         .collect();
        //     let data = rmp_serde::to_vec(&list).expect("serialize achievement data");
        //     let data = base64::prelude::BASE64_STANDARD.encode(data);
        //     if let Err(e) = crate::platform::write_data_file(ACHIEVEMENT_FILE_NAME, &data) {
        //         log::warn!("cannot write achievement data: {}", e);
        //     }
        // }
    }
}
