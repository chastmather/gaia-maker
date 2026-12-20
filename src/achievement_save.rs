use std::time::Duration;

use base64::Engine;
use bevy::prelude::*;
use fnv::FnvHashSet;
use num_traits::FromPrimitive;

use crate::{
    GameState,
    audio::SoundEffectPlayer,
    planet::{
        Achievement, Params, Planet, Resources, Sim, TileEventsView, Tiles, check_achievements,
    },
};

#[derive(Debug, Resource)]
pub struct UnlockedAchievements(pub FnvHashSet<Achievement>);

#[derive(Default, Debug, Resource)]
pub struct AchievementNotification {
    pub achievement: Option<Achievement>,
    timer: Option<Timer>,
}

const ACHIEVEMENT_FILE_NAME: &str = "saves/achievements";

// Historical location, kept readable so existing unlocks survive the spelling fix.
const LEGACY_ACHIEVEMENT_FILE_NAME: &str = "saves/achivements";

const CHECK_ACHIEVEMENT_INTERVAL_CYCLES: u64 = 10;

const ACHIEVEMENT_NOTIFICATION_DURATION: Duration = Duration::from_secs(5);

#[derive(Debug)]
pub struct AchievementPlugin;

impl Plugin for AchievementPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<AchievementNotification>()
            .add_systems(OnExit(GameState::AssetLoading), load_unlocked_achievement)
            .add_systems(
                FixedUpdate,
                check_periodic.run_if(in_state(GameState::InGame)),
            );
    }
}

fn load_unlocked_achievement(mut command: Commands) {
    let mut achievements = FnvHashSet::default();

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

fn check_periodic(
    planet: Res<Planet>,
    res: Res<Resources>,
    params: Res<Params>,
    mut unlocked_achievements: ResMut<UnlockedAchievements>,
    mut achievement_notification: ResMut<AchievementNotification>,
    mut sim: ResMut<Sim>,
    civs: Res<crate::planet::Civs>,
    tiles: Tiles,
    tile_events: TileEventsView,
    mut se_player: SoundEffectPlayer,
    time: Res<Time<Real>>,
) {
    if let Some(timer) = &mut achievement_notification.timer {
        timer.tick(time.delta());
        if timer.is_finished() {
            *achievement_notification = AchievementNotification::default();
        }
    }

    if planet.cycles % CHECK_ACHIEVEMENT_INTERVAL_CYCLES != 0 {
        return;
    }

    let mut new_achievements = FnvHashSet::default();

    check_achievements(
        &planet,
        &tiles,
        &res,
        &unlocked_achievements.0,
        &mut new_achievements,
        &params,
        &sim,
        &civs,
        &tile_events,
    );

    sim.new_achievements.extend(new_achievements);

    let mut unlocked = false;

    for new_achievement in sim.new_achievements.drain() {
        if unlocked_achievements.0.contains(&new_achievement) {
            continue;
        }

        log::info!("get achievement {:?}", new_achievement);
        unlocked_achievements.0.insert(new_achievement);
        unlocked = true;
        achievement_notification.achievement = Some(new_achievement);
        achievement_notification.timer = Some(Timer::new(
            ACHIEVEMENT_NOTIFICATION_DURATION,
            TimerMode::Once,
        ));

        let name = new_achievement.upper_snake_case();
        crate::platform::client::send_request(
            crate::platform::client::Request::UnlockAchievement { name },
        );
    }

    if unlocked {
        if !crate::platform::client::running_as_client() {
            se_player.play("achievement");
        }

        let list: Vec<u16> = unlocked_achievements
            .0
            .iter()
            .map(|achievement| *achievement as u16)
            .collect();
        let data = rmp_serde::to_vec(&list).expect("serialize achievement data");
        let data = base64::prelude::BASE64_STANDARD.encode(data);
        if let Err(e) = crate::platform::write_data_file(ACHIEVEMENT_FILE_NAME, &data) {
            log::warn!("cannot write achievement data: {}", e);
        }
    }
}
