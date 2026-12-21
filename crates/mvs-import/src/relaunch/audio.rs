//! The cooked Wwise 140 event graph and media in the local Relaunch archive.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;

use indexmap::IndexMap;
use mvs_data::sound::{
    Action, ActionKind, ActionScope, EventBank, EventEntry, InitBank, MediaRef, Obj, Parent, PlayMode, PlaylistItem,
    RanSeq, RandomMode, Sound, SwitchCntr, SwitchPackage, TransitionMode, decode_bank, encode_bank, short_id,
};
use mvs_iostore::{IoStoreSet, RelaunchMount, find_key_in_exe};
use mvs_pak::{AesKey, PakSet};

use crate::kinds::sound::ReleaseWemEncoder;

pub(super) struct AudioPacks {
    pub(super) media: IndexMap<String, Vec<u8>>,
    pub(super) banks: IndexMap<String, Vec<u8>>,
    pub(super) events: BTreeSet<String>,
}

fn u32_at(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
}

fn u16_at(bytes: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(bytes.get(at..at + 2)?.try_into().ok()?))
}

fn ids_at(bytes: &[u8], at: usize) -> Option<(Vec<u32>, usize)> {
    let count = u32_at(bytes, at)? as usize;
    let end = (at + 4).checked_add(count.checked_mul(4)?)?;
    let ids = bytes.get(at + 4..end)?.as_chunks::<4>().0.iter().map(|item| u32_at(item, 0)).collect::<Option<_>>()?;
    Some((ids, end))
}

struct Bank<'a> {
    items: BTreeMap<u32, (u8, &'a [u8])>,
    media: BTreeMap<u32, &'a [u8]>,
}

impl<'a> Bank<'a> {
    fn parse(mut bytes: &'a [u8]) -> Option<Self> {
        let mut chunks = HashMap::new();
        while !bytes.is_empty() {
            let key = bytes.get(..4)?;
            let size = u32_at(bytes, 4)? as usize;
            let (chunk, rest) = bytes.get(8..)?.split_at_checked(size)?;
            if chunks.insert(key, chunk).is_some() {
                return None;
            }
            bytes = rest;
        }
        if u32_at(chunks.get(b"BKHD".as_slice())?, 0)? != 140 {
            return None;
        }
        let media_data = chunks.get(b"DATA".as_slice())?;
        let media = chunks
            .get(b"DIDX".as_slice())?
            .as_chunks::<12>()
            .0
            .iter()
            .map(|record| {
                let id = u32_at(record, 0)?;
                let offset = u32_at(record, 4)? as usize;
                let size = u32_at(record, 8)? as usize;
                Some((id, media_data.get(offset..offset.checked_add(size)?)?))
            })
            .collect::<Option<BTreeMap<_, _>>>()?;
        let hierarchy = *chunks.get(b"HIRC".as_slice())?;
        let count = u32_at(hierarchy, 0)? as usize;
        let mut items = BTreeMap::new();
        let mut data = hierarchy.get(4..)?;
        for _ in 0..count {
            let kind = *data.first()?;
            let size = u32_at(data, 1)? as usize;
            let (record, remaining) = data.get(5..)?.split_at_checked(size)?;
            let id = u32_at(record, 0)?;
            if items.insert(id, (kind, record.get(4..)?)).is_some() {
                return None;
            }
            data = remaining;
        }
        data.is_empty().then_some(Self { items, media })
    }

    fn event_actions(&self, id: u32) -> Option<Vec<u32>> {
        let &(4, bytes) = self.items.get(&id)? else { return None };
        // Wwise's variable-length count stores seven bits per byte, most significant group first.
        let mut count = 0usize;
        for (i, byte) in bytes.iter().copied().take(5).enumerate() {
            count = count.checked_mul(128)?.checked_add(usize::from(byte & 127))?;
            if byte & 128 == 0 {
                let actions = bytes.get(i + 1..)?;
                if actions.len() != count.checked_mul(4)? {
                    return None;
                }
                return actions.as_chunks::<4>().0.iter().map(|a| u32_at(a, 0)).collect();
            }
        }
        None
    }

    fn action(&self, id: u32) -> Option<Action> {
        let &(3, bytes) = self.items.get(&id)? else { return None };
        let scope = match *bytes.first()? {
            1 => ActionScope::GameObject,
            2 => ActionScope::Global,
            3 => ActionScope::GameObjectId,
            4 => ActionScope::All,
            5 => ActionScope::GlobalGameObject,
            _ => return None,
        };
        let kind = match *bytes.get(1)? {
            1 => ActionKind::Stop,
            4 => ActionKind::Play,
            30 => ActionKind::Seek,
            33 => ActionKind::PlayEvent,
            _ => return None,
        };
        Some(Action { scope, kind, target: Some(u32_at(bytes, 2)?), is_bus: *bytes.get(6)? != 0, ..Action::default() })
    }

    fn container(&self, bytes: &[u8]) -> Option<RanSeq> {
        // The random/sequence record ends with the child list and weighted playlist. Validate both counts
        // and every child ID to locate this fixed tail independently of the optional node properties.
        let max = bytes.len().checked_sub(30)? / 12;
        let mut candidates = (1..=max).filter_map(|n| {
            let at = bytes.len().checked_sub(6 + 12 * n)?;
            let playlist_at = at + 4 + 4 * n;
            if u32_at(bytes, at)? as usize != n || usize::from(u16_at(bytes, playlist_at)?) != n {
                return None;
            }
            let children: Vec<u32> = bytes
                .get(at + 4..playlist_at)?
                .as_chunks::<4>()
                .0
                .iter()
                .map(|b| u32_at(b, 0))
                .collect::<Option<_>>()?;
            let playlist: Vec<PlaylistItem> = bytes
                .get(playlist_at + 2..)?
                .as_chunks::<8>()
                .0
                .iter()
                .map(|b| Some(PlaylistItem { id: u32_at(b, 0)?, weight: u32_at(b, 4)? }))
                .collect::<Option<_>>()?;
            if !children.iter().all(|id| self.items.contains_key(id))
                || children.iter().copied().collect::<BTreeSet<_>>() != playlist.iter().map(|i| i.id).collect()
            {
                return None;
            }
            let mode = match bytes[at - 2] {
                0 => PlayMode::Random,
                1 => PlayMode::Sequence,
                _ => return None,
            };
            let random_mode = match bytes[at - 3] {
                0 => RandomMode::Normal,
                1 => RandomMode::Shuffle,
                _ => return None,
            };
            let transition = match bytes[at - 4] {
                0 => TransitionMode::Disabled,
                1 => TransitionMode::CrossFadeAmp,
                2 => TransitionMode::CrossFadePower,
                3 => TransitionMode::Delay,
                4 => TransitionMode::SampleAccurate,
                5 => TransitionMode::TriggerRate,
                _ => return None,
            };
            let f = |i| Some(f64::from(f32::from_bits(u32_at(bytes, i)?)));
            let flags = bytes[at - 1];
            let playlist = if flags & 1 == 0 {
                playlist.into_iter().map(|i| PlaylistItem { weight: 1, ..i }).collect()
            } else {
                playlist
            };
            Some(RanSeq {
                children,
                playlist,
                mode,
                random_mode,
                transition,
                loop_count: u16_at(bytes, at - 24)?,
                avoid_repeat: u16_at(bytes, at - 6)?,
                transition_time: f(at - 18)?,
                transition_mod: [f(at - 14)?, f(at - 10)?],
                continuous: flags & 8 != 0,
                global: flags & 16 != 0,
                reset_each_play: flags & 2 != 0,
                ..RanSeq::default()
            })
        });
        let first = candidates.next()?;
        candidates.next().is_none().then_some(first)
    }

    fn switch_container(&self, bytes: &[u8]) -> Option<SwitchCntr> {
        // The node prefix has optional properties. Identify its switch table by validating the default,
        // child IDs, package membership, and exact size of the switch-parameter records.
        let mut matches = (0..bytes.len()).filter_map(|start| {
            let group_type = *bytes.get(start)?;
            if group_type > 1 || *bytes.get(start + 9)? > 1 {
                return None;
            }
            let group = u32_at(bytes, start + 1)?;
            let default = u32_at(bytes, start + 5)?;
            let (children, mut at) = ids_at(bytes, start + 10)?;
            if children.is_empty() || children.iter().any(|id| !self.items.contains_key(id)) {
                return None;
            }
            let count = u32_at(bytes, at)? as usize;
            at += 4;
            if count > bytes.len().saturating_sub(at) / 8 {
                return None;
            }
            let mut packages = Vec::with_capacity(count);
            for _ in 0..count {
                let switch = u32_at(bytes, at)?;
                let (nodes, next) = ids_at(bytes, at + 4)?;
                if nodes.iter().any(|id| !children.contains(id)) {
                    return None;
                }
                packages.push(SwitchPackage { switch, nodes });
                at = next;
            }
            if !packages.iter().any(|package| package.switch == default) {
                return None;
            }
            let params = u32_at(bytes, at)? as usize;
            let trailing = bytes.get(at + 4..)?;
            if params.checked_mul(14)? != trailing.len()
                || trailing.as_chunks::<14>().0.iter().any(|p| !u32_at(p, 0).is_some_and(|id| children.contains(&id)))
            {
                return None;
            }
            Some(SwitchCntr { children, group_type, group, default, packages, ..SwitchCntr::default() })
        });
        let first = matches.next()?;
        matches.next().is_none().then_some(first)
    }

    fn layer_container(&self, bytes: &[u8]) -> Option<Parent> {
        // A layer with no RTPC associations ends in a zero layer count and a false continuous flag.
        let tail = bytes.len().checked_sub(5)?;
        if bytes[tail..] != [0; 5] {
            return None;
        }
        let mut matches = (0..tail).filter_map(|start| {
            let (children, end) = ids_at(bytes, start)?;
            (end == tail && !children.is_empty() && children.iter().all(|id| self.items.contains_key(id)))
                .then_some(children)
        });
        let children = matches.next()?;
        matches.next().is_none().then_some(Parent { children, ..Parent::default() })
    }

    fn add_event(&self, id: u32, name: &str) -> Option<EventBank> {
        let actions = self.event_actions(id)?;
        let mut result = EventBank { name: name.to_owned(), id, actions, ..EventBank::default() };
        let mut pending = result.actions.clone();
        while let Some(next) = pending.pop() {
            if next == id || result.objs.contains_key(&next) || result.posted.contains_key(&next) {
                continue;
            }
            let &(kind, bytes) = self.items.get(&next)?;
            let obj = match kind {
                2 => {
                    // AkBankSourceData: codec plug-in, stream type byte, then source ID.
                    if u32_at(bytes, 0)? != 0x0004_0001 {
                        return None;
                    }
                    Obj::SoundSfxVoice(Sound { src: u32_at(bytes, 5)?, ..Sound::default() })
                }
                3 => {
                    let action = self.action(next)?;
                    pending.push(action.target?);
                    Obj::EventAction(action)
                }
                4 => {
                    let actions = self.event_actions(next)?;
                    pending.extend(actions.iter().copied());
                    result.posted.insert(next, actions);
                    continue;
                }
                5 => {
                    let container = self.container(bytes)?;
                    pending.extend(container.children.iter().copied());
                    Obj::RandomSequenceContainer(container)
                }
                6 => {
                    let container = self.switch_container(bytes)?;
                    pending.extend(container.children.iter().copied());
                    Obj::SwitchContainer(container)
                }
                9 => {
                    let container = self.layer_container(bytes)?;
                    pending.extend(container.children.iter().copied());
                    Obj::LayerContainer(container)
                }
                _ => return None,
            };
            result.objs.insert(next, obj);
        }
        Some(result)
    }
}

fn open_pak(mount: &RelaunchMount, exe: &Path) -> Result<PakSet, String> {
    let set = IoStoreSet::open_dir(&mount.paks_dir, None, None).map_err(|e| e.to_string())?;
    let directory = set
        .containers
        .iter()
        .find_map(|c| c.toc.encrypted_directory_index.as_deref())
        .ok_or("release archive has no directory index")?;
    let key =
        find_key_in_exe(exe, directory).map_err(|e| e.to_string())?.key.ok_or("release archive key was not found")?;
    let files = [mount.paks_dir.join("pakchunk0-Windows.pak")];
    PakSet::open(&files, &AesKey(key.0)).map_err(|e| e.to_string())
}

pub(super) fn convert_audio(
    mount: &RelaunchMount,
    code: &str,
    event_paths: &IndexMap<String, String>,
    init_bytes: &[u8],
    warnings: &mut Vec<String>,
) -> Result<AudioPacks, String> {
    let exe = mount.exe_path.as_deref().ok_or("release executable was not found")?;
    let pak = open_pak(mount, exe)?;
    let encoder = ReleaseWemEncoder::new(&std::fs::read(exe).map_err(|e| e.to_string())?)?;
    let mut init: InitBank = decode_bank(init_bytes, "Classic InitBank").map_err(|e| e.to_string())?;
    let mut output = AudioPacks { media: IndexMap::new(), banks: IndexMap::new(), events: BTreeSet::new() };
    let mut refs: BTreeMap<u32, Option<MediaRef>> = BTreeMap::new();
    let mut unsupported = 0;
    for (prefix, localized) in [("sfx", false), ("vo", true), ("announcer", true), ("blastbox", false)] {
        let file = format!("{prefix}_{code}.bnk").to_ascii_lowercase();
        let Some(path) = pak.paths().find(|path| {
            let low = path.to_ascii_lowercase();
            low.ends_with(&format!("/{file}")) && low.contains("/english(us)/") == localized
        }) else {
            continue;
        };
        let bytes = pak.read(path).map_err(|e| e.to_string())?;
        let bank = Bank::parse(&bytes).ok_or_else(|| format!("{path}: could not decode Wwise 140 bank"))?;
        for (name, path) in event_paths {
            let id = short_id(name);
            if !matches!(bank.items.get(&id), Some((4, _))) || init.events.contains_key(name) {
                continue;
            }
            let Some(mut event) = bank.add_event(id, name) else {
                unsupported += 1;
                continue;
            };
            for src in event.objs.values().filter_map(|obj| match obj {
                Obj::SoundSfxVoice(sound) => Some(sound.src),
                _ => None,
            }) {
                let reference = refs.entry(src).or_insert_with(|| {
                    let media_path = format!("/Sound/Relaunch/{src}");
                    let pak_media = || {
                        let name = format!("/{src}.wem");
                        pak.paths()
                            .find(|p| {
                                p.ends_with(&name) && p.to_ascii_lowercase().contains("/english(us)/") == localized
                            })
                            .and_then(|p| pak.read(p).ok())
                    };
                    let encode = |wem: &[u8]| encoder.encode(wem, &media_path);
                    let from_bank = bank.media.get(&src).and_then(|bytes| encode(bytes).ok());
                    let encoded = from_bank.or_else(|| pak_media().as_deref().and_then(|bytes| encode(bytes).ok()));
                    if let Some(encoded) = encoded {
                        output.media.entry(encoded.setup_path).or_insert(encoded.setup);
                        output.media.insert(media_path, encoded.medium);
                        Some(encoded.reference)
                    } else {
                        warnings.push(format!("{name}: Wwise media {src} is unavailable or unsupported"));
                        None
                    }
                });
                if let Some(reference) = reference {
                    event.media.insert(src, reference.clone());
                }
            }
            let all_media = event.objs.values().all(|obj| match obj {
                Obj::SoundSfxVoice(sound) => event.media.contains_key(&sound.src),
                _ => true,
            });
            if !all_media {
                unsupported += 1;
                continue;
            }
            init.events.insert(
                name.clone(),
                EventEntry {
                    path: path.clone(),
                    localized,
                    dur: event.dur,
                    pairs: crate::kinds::soundbank::event_pairs(&event),
                },
            );
            output.banks.insert(path.clone(), encode_bank(&event));
            output.events.insert(name.clone());
        }
    }
    if unsupported != 0 {
        warnings.push(format!("release audio: {unsupported} events require unsupported Wwise nodes or media"));
    }
    if !output.banks.is_empty() {
        output.banks.insert(mvs_data::sound::INIT_BANK.into(), encode_bank(&init));
    }
    Ok(output)
}
