use crate::civilization::civ::{Age, Civs};
use std::time::Duration;

use bevy::{ecs::system::SystemParam, prelude::*};
use bevy_kira_audio::prelude::*;
use rand::seq::IteratorRandom;
use serde::{Deserialize, Serialize};

use crate::{GameState, assets::SoundEffectSources};

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize, Resource)]
pub struct AudioConfig {
    pub sound_effect_volume: u8,
    pub bgm_volume: u8,
}

impl Default for AudioConfig {
    fn default() -> Self {
        Self {
            sound_effect_volume: 70,
            bgm_volume: 70,
        }
    }
}

const TRANSITION_FADE: Duration = Duration::from_secs(3);

#[derive(Clone, Copy, Debug)]
pub struct GameAudioPlugin;

impl Plugin for GameAudioPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(AudioPlugin)
            .add_audio_channel::<SEChannel>()
            .init_resource::<SoundEffectState>()
            .add_systems(OnExit(GameState::AssetLoading), apply_volume)
            .add_systems(
                Update,
                (
                    apply_volume.run_if(resource_changed::<AudioConfig>),
                    update_bgm,
                ),
            );

        #[cfg(target_arch = "wasm32")]
        app.add_observer(stop_music_on_new_planet);
    }
}

fn apply_volume(conf: Res<AudioConfig>, music: Res<Audio>, effects: Res<AudioChannelSE>) {
    music.set_volume(conf.bgm_volume as f32 / 100.0);
    effects.set_volume(conf.sound_effect_volume as f32 / 100.0);
}

struct CurrentTrack {
    source: AssetId<AudioSource>,
    instance: Handle<AudioInstance>,
    fade: Option<ScheduledFade>,
}

struct ScheduledFade {
    timer: Timer,
    duration: Duration,
}

fn update_bgm(
    mut current: Local<Option<CurrentTrack>>,
    state: Res<State<GameState>>,
    music: Res<Audio>,
    list: If<Res<MusicList>>,
    server: Res<AssetServer>,
    time: Res<Time<Real>>,
    civs: Res<Civs>,
) {
    if let Some(track) = current.as_mut() {
        match music.state(&track.instance) {
            PlaybackState::Stopped => {}
            PlaybackState::Stopping { .. } => return,
            _ if state.is_changed() => {
                track.fade = None;
                fade_out(&music, TRANSITION_FADE);
                return;
            }
            _ => {
                if let Some(fade) = &mut track.fade
                    && fade.timer.tick(time.delta()).just_finished()
                {
                    fade_out(&music, fade.duration);
                }
                return;
            }
        }
    }

    match state.get() {
        GameState::AssetLoading => {}
        GameState::MainMenu => {
            if let Some(source) = &list.main_menu
                && server.is_loaded(source.id())
            {
                *current = Some(CurrentTrack {
                    source: source.id(),
                    instance: music.play(source.clone()).looped().handle(),
                    fade: None,
                });
            }
        }
        GameState::InGame => {
            let previous = current.as_ref().map(|track| track.source);
            if let Some(track) = list.choose(&civs, previous) {
                *current = Some(track.play(&music));
            }
        }
    }
}

fn fade_out(music: &Audio, duration: Duration) {
    music
        .stop()
        .fade_out(AudioTween::new(duration, AudioEasing::InPowi(3)));
}

#[derive(Default, Resource)]
struct MusicList {
    main_menu: Option<Handle<AudioSource>>,
    planet: Vec<PlanetTrack>,
}

struct PlanetTrack {
    source: Handle<AudioSource>,
    kind: MusicKind,
    looping: Option<MusicLoop>,
}

struct MusicLoop {
    from: f64,
    until: Option<f64>,
    play_for: Duration,
    fade_out: Duration,
}

impl PlanetTrack {
    fn play(&self, music: &Audio) -> CurrentTrack {
        music.stop();
        let mut play = music.play(self.source.clone());
        let fade = self.looping.as_ref().map(|settings| {
            play.loop_from(settings.from);
            if let Some(until) = settings.until {
                play.loop_until(until);
            }
            ScheduledFade {
                timer: Timer::new(settings.play_for, TimerMode::Once),
                duration: settings.fade_out,
            }
        });
        CurrentTrack {
            source: self.source.id(),
            instance: play.handle(),
            fade,
        }
    }
}

impl MusicList {
    fn choose(&self, civs: &Civs, previous: Option<AssetId<AudioSource>>) -> Option<&PlanetTrack> {
        let mut eligible = self
            .planet
            .iter()
            .filter(|track| track.kind.is_eligible_for(civs));
        eligible
            .clone()
            .filter(|track| Some(track.source.id()) != previous)
            .choose(&mut rand::rng())
            .or_else(|| eligible.next())
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Deserialize)]
enum MusicKind {
    MainMenu,
    RandomPlanet,
    Uncivilized,
    Civilization,
    Industrial,
}

impl MusicKind {
    fn is_eligible_for(self, civs: &Civs) -> bool {
        match self {
            Self::MainMenu => false,
            Self::RandomPlanet => true,
            Self::Uncivilized => !civs.iter().any(|civ| civ.total_pop > 0),
            Self::Civilization => civs.iter().any(|civ| civ.total_pop > 1_000),
            Self::Industrial => civs
                .iter()
                .any(|civ| civ.most_advanced_age >= Age::Industrial && civ.total_pop > 10_000),
        }
    }
}

pub fn set_music_list(
    mut commands: Commands,
    music_list_assets: Res<Assets<MusicListAsset>>,
    asset_server: Res<AssetServer>,
) {
    let mut list = MusicList::default();
    for item in music_list_assets.iter().flat_map(|(_, list)| &list.0) {
        let source = asset_server.load(format!("music/{}", item.path));
        if item.kind == MusicKind::MainMenu {
            list.main_menu = Some(source);
        } else {
            list.planet.push(PlanetTrack {
                source,
                kind: item.kind,
                looping: item.loop_settings(),
            });
        }
    }
    commands.insert_resource(list);
}

#[derive(Clone, Debug, Deserialize, Asset, TypePath)]
#[serde(transparent)]
pub struct MusicListAsset(Vec<MusicListAssetItem>);

/// An item in `assets/music/list.music.ron`. Times are in seconds.
#[derive(Clone, Debug, Deserialize)]
struct MusicListAssetItem {
    kind: MusicKind,
    path: String,
    #[allow(unused)]
    author: String,
    #[serde(default, with = "serde_with::rust::unwrap_or_skip")]
    n_loop: Option<usize>,
    #[serde(default)]
    length: f64,
    #[serde(default)]
    fade_out: f64,
    #[serde(default)]
    loop_from: f64,
    #[serde(default, with = "serde_with::rust::unwrap_or_skip")]
    loop_until: Option<f64>,
}

impl MusicListAssetItem {
    fn loop_settings(&self) -> Option<MusicLoop> {
        let count = self.n_loop.filter(|&count| count > 1)?;
        let end = self.loop_until.unwrap_or(self.length);
        let repeated = (end - self.loop_from).max(0.0);
        let tail = (self.length - end).max(0.0);
        let total = self.loop_from + repeated * count as f64 + tail;
        Some(MusicLoop {
            from: self.loop_from,
            until: self.loop_until,
            play_for: Duration::from_secs_f64(total - self.fade_out),
            fade_out: Duration::from_secs_f64(self.fade_out),
        })
    }
}

#[derive(Clone, Copy, Debug, Resource)]
pub struct SEChannel;

pub type AudioChannelSE = AudioChannel<SEChannel>;

#[derive(Default, Resource)]
pub enum SoundEffectState {
    #[default]
    Idle,
    Normal(Handle<AudioInstance>),
    HighPriority(Handle<AudioInstance>),
}

#[derive(SystemParam)]
pub struct SoundEffectPlayer<'w> {
    sources: Res<'w, SoundEffectSources>,
    channel: Res<'w, AudioChannelSE>,
    state: ResMut<'w, SoundEffectState>,
}

impl SoundEffectPlayer<'_> {
    pub fn play(&mut self, name: &str) {
        self.play_with_priority(name, false);
    }

    pub fn play_with_priority(&mut self, name: &str, high_priority: bool) {
        if !high_priority
            && let SoundEffectState::HighPriority(handle) = &*self.state
            && matches!(
                self.channel.state(handle),
                PlaybackState::Queued | PlaybackState::Playing { .. }
            )
        {
            return;
        }

        let path = compact_str::format_compact!("se/{name}.ogg");
        let Some(source) = self.sources.sound_effects.get(path.as_str()) else {
            log::warn!("unknown sound effect {path}");
            return;
        };
        self.channel.stop();
        let instance = self.channel.play(source.clone()).handle();
        *self.state = if high_priority {
            SoundEffectState::HighPriority(instance)
        } else {
            SoundEffectState::Normal(instance)
        };
    }

    pub fn play_if_stopped(&mut self, name: &str) {
        if !self.channel.is_playing_sound() {
            self.play(name);
        }
    }

    pub fn is_playing(&self) -> bool {
        self.channel.is_playing_sound()
            || match &*self.state {
                SoundEffectState::Idle => false,
                SoundEffectState::Normal(handle) | SoundEffectState::HighPriority(handle) => {
                    matches!(self.channel.state(handle), PlaybackState::Queued)
                }
            }
    }
}

/// Workaround for noise in wasm
#[cfg(target_arch = "wasm32")]
fn stop_music_on_new_planet(on: On<crate::manage_planet::ManagePlanet>, music: Res<Audio>) {
    if matches!(on.event(), crate::manage_planet::ManagePlanet::New(_)) {
        music.stop();
    }
}
