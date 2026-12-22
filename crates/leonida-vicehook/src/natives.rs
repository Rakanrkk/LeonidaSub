//! Native calls for GTA VI build 1794606036.
//!
//! `scripts/gen_natives.py` converts selected names and IDs from the [ScriptHook VI NativeDB]
//! via [ViceHook] into Rust constants, retaining the original confidence ratings.
//! The data is licensed under [CC BY 4.0]. See `NOTICE.md` for attribution.
//!
//! [ScriptHook VI NativeDB]: https://github.com/modpapi/scripthook-vi/blob/505c54aa90cecba32b4bcf3b325e5c89a20ca0d6/nativedb/README.md
//! [ViceHook]: https://github.com/0x000NULL/vicehook/blob/496b2150291f2bfaa74271e2d0c8d391a270cc79/data/natives-1794606036.json
//! [CC BY 4.0]: https://creativecommons.org/licenses/by/4.0/

use crate::abi::ViceHook;
use crate::types::{Entity, Hash, Ped, ScrVector3, Vector3};

#[inline]
fn vh_checked(hash: u64) -> Option<&'static ViceHook> {
    let vh = ViceHook::get()?;
    if !vh.native_exists(hash) {
        return None;
    }
    Some(vh)
}

#[inline]
fn push_entity(e: Entity) -> [u64; 2] {
    [e.a, e.b]
}

#[inline]
fn push_vec3(v: Vector3) -> [u64; 2] {
    let c0 = (v.x.to_bits() as u64) | ((v.y.to_bits() as u64) << 32);
    let c1 = v.z.to_bits() as u64;
    [c0, c1]
}

#[inline]
unsafe fn read_vec3_as_scr(res: *const u64) -> ScrVector3 {
    let v = *(res as *const Vector3);
    ScrVector3::from(v)
}

#[inline]
unsafe fn read_entity(res: *const u64) -> Entity {
    if res.is_null() {
        return Entity::NONE;
    }
    Entity {
        a: *res,
        b: *res.add(1),
    }
}

#[inline]
unsafe fn read_bool(res: *const u64) -> bool {
    !res.is_null() && (*res as i32) != 0
}

#[inline]
unsafe fn read_i32(res: *const u64) -> i32 {
    if res.is_null() {
        0
    } else {
        *res as i32
    }
}

#[inline]
unsafe fn read_u32(res: *const u64) -> u32 {
    if res.is_null() {
        0
    } else {
        *res as u32
    }
}

// BEGIN GENERATED NATIVE IDS
/// `PLAYER::PLAYER_PED_ID` (confidence `verified-medium`)
pub const HASH_PLAYER_PED_ID: u64 = 0x6471F11FF69D8A77;
/// `PED::GET_PED_NEARBY_PEDS` (confidence `corroborated`)
pub const HASH_GET_PED_NEARBY_PEDS: u64 = 0x8173B594DC070A03;
/// `PED::GET_CLOSEST_PED` (confidence `corroborated`)
pub const HASH_GET_CLOSEST_PED: u64 = 0x58807E9B3CC54789;
/// `ENTITY::DOES_ENTITY_EXIST` (confidence `corroborated`)
pub const HASH_DOES_ENTITY_EXIST: u64 = 0xD1F0E9882BD42914;
/// `ENTITY::IS_ENTITY_DEAD` (confidence `corroborated`)
pub const HASH_IS_ENTITY_DEAD: u64 = 0x18AFB44582A4E077;
/// `ENTITY::GET_ENTITY_COORDS` (confidence `verified-medium`)
pub const HASH_GET_ENTITY_COORDS: u64 = 0x6C660BB25792A0F9;
/// `PED::GET_PED_BONE_COORDS` (confidence `corroborated`)
pub const HASH_GET_PED_BONE_COORDS: u64 = 0xBF1794B1E83F8039;
/// `ENTITY::GET_WORLD_POSITION_OF_ENTITY_BONE` (confidence `corroborated`)
pub const HASH_GET_WORLD_POSITION_OF_ENTITY_BONE: u64 = 0xCB97E35A7D305AF1;
/// `ENTITY::GET_ENTITY_BONE_INDEX_BY_NAME` (confidence `corroborated`)
pub const HASH_GET_ENTITY_BONE_INDEX_BY_NAME: u64 = 0x3893EDB145357016;
/// `CAM::IS_GAMEPLAY_CAM_RENDERING` (confidence `corroborated`)
pub const HASH_IS_GAMEPLAY_CAM_RENDERING: u64 = 0xB7CB1BED799F158E;
/// `CAM::IS_CINEMATIC_CAM_RENDERING` (confidence `corroborated`)
pub const HASH_IS_CINEMATIC_CAM_RENDERING: u64 = 0xCE552407408387F8;
/// `PED::IS_PED_IN_ANY_VEHICLE` (confidence `corroborated`)
pub const HASH_IS_PED_IN_ANY_VEHICLE: u64 = 0xE2DA35F466854298;
/// `CAM::GET_FINAL_RENDERED_CAM_COORD` (confidence `corroborated`)
pub const HASH_GET_FINAL_RENDERED_CAM_COORD: u64 = 0x13D4BE90ACAD1FDA;
/// `GRAPHICS::GET_SCREEN_COORD_FROM_WORLD_COORD` (confidence `corroborated`)
pub const HASH_GET_SCREEN_COORD_FROM_WORLD_COORD: u64 = 0x3374F13934AF2850;
/// `ENTITY::HAS_ENTITY_CLEAR_LOS_TO_ENTITY` (confidence `corroborated`)
pub const HASH_HAS_ENTITY_CLEAR_LOS_TO_ENTITY: u64 = 0xD2DC5E5303200848;
/// `AUDIO::GET_PLAYER_RADIO_STATION_INDEX` (confidence `corroborated`)
pub const HASH_GET_PLAYER_RADIO_STATION_INDEX: u64 = 0x3F95236C1750883B;
/// `AUDIO::GET_RADIO_STATION_NAME` (confidence `corroborated`)
pub const HASH_GET_RADIO_STATION_NAME: u64 = 0xFB9357464D7135EA;
/// `AUDIO::GET_PLAYER_RADIO_STATION_GENRE` (confidence `inferred-medium`)
pub const HASH_GET_PLAYER_RADIO_STATION_GENRE: u64 = 0x0329D4DB2FC4C2D5;
/// `AUDIO::AUDIO_IS_MUSIC_PLAYING` (confidence `corroborated`)
pub const HASH_AUDIO_IS_MUSIC_PLAYING: u64 = 0xB01105C17BA003C5;
/// `AUDIO::GET_MUSIC_PLAYTIME` (confidence `corroborated`)
pub const HASH_GET_MUSIC_PLAYTIME: u64 = 0x3BEBAF84185F2DC2;
/// `AUDIO::DOES_PLAYER_VEH_HAVE_RADIO` (confidence `corroborated`)
pub const HASH_DOES_PLAYER_VEH_HAVE_RADIO: u64 = 0x0045375EEF69681D;
/// `AUDIO::IS_RADIO_RETUNING` (confidence `corroborated`)
pub const HASH_IS_RADIO_RETUNING: u64 = 0xB5DEB19A5EAE58C6;
/// `AUDIO::IS_ANY_SPEECH_PLAYING` (confidence `corroborated`)
pub const HASH_IS_ANY_SPEECH_PLAYING: u64 = 0xA05C61368D6F8DCA;
/// `AUDIO::IS_AMBIENT_SPEECH_PLAYING` (confidence `corroborated`)
pub const HASH_IS_AMBIENT_SPEECH_PLAYING: u64 = 0x66F840526F8D374B;
/// `AUDIO::IS_SCRIPTED_SPEECH_PLAYING` (confidence `corroborated`)
pub const HASH_IS_SCRIPTED_SPEECH_PLAYING: u64 = 0x338F7B0B33655E72;
/// `AUDIO::_GET_LAST_PLAYED_SPEECH_FOR_PED` (confidence `guide`)
pub const HASH__GET_LAST_PLAYED_SPEECH_FOR_PED: u64 = 0x897996699400483D;
/// `AUDIO::GET_AMBIENT_VOICE_NAME_HASH` (confidence `inferred-medium`)
pub const HASH_GET_AMBIENT_VOICE_NAME_HASH: u64 = 0xAB0564C417F0A05F;
/// `PLAYER::GET_PLAYER_WANTED_LEVEL` (confidence `verified-medium`)
pub const HASH_GET_PLAYER_WANTED_LEVEL: u64 = 0xF6740262543ACD06;
/// `LAW::GET_WANTED_SCORE` (confidence `corroborated`)
pub const HASH_GET_WANTED_SCORE: u64 = 0xB7E09B7422A029FE;
/// `LAW::_GET_CRIME_DISPATCH_TYPE_FOR_PLAYER` (confidence `guide`)
pub const HASH__GET_CRIME_DISPATCH_TYPE_FOR_PLAYER: u64 = 0xEBE3619BEB718537;
/// `AUDIO::CANCEL_ALL_POLICE_REPORTS` (confidence `corroborated`)
pub const HASH_CANCEL_ALL_POLICE_REPORTS: u64 = 0x898F4E904B06F050;
/// `CAM::IS_SCREEN_FADED_OUT` (confidence `corroborated`)
pub const HASH_IS_SCREEN_FADED_OUT: u64 = 0x20D007B80AB8D37F;
/// `CAM::IS_SCREEN_FADING_OUT` (confidence `corroborated`)
pub const HASH_IS_SCREEN_FADING_OUT: u64 = 0x184772FFFD0C6410;
/// `GRAPHICS::ENABLE_MOVIE_SUBTITLES` (confidence `inferred-medium`)
pub const HASH_ENABLE_MOVIE_SUBTITLES: u64 = 0xCBF612621AD6D7E4;
// END GENERATED NATIVE IDS

// ---- 玩家 / 实体 / 路人 ----

pub fn player_ped_id() -> Option<Ped> {
    let vh = vh_checked(HASH_PLAYER_PED_ID)?;
    unsafe { Some(read_entity(vh.invoke_native_raw(HASH_PLAYER_PED_ID, &[]))) }
}

pub fn does_entity_exist(entity: Entity) -> bool {
    let Some(vh) = vh_checked(HASH_DOES_ENTITY_EXIST) else {
        return false;
    };
    unsafe { read_bool(vh.invoke_native_raw(HASH_DOES_ENTITY_EXIST, &push_entity(entity))) }
}

pub fn is_entity_dead(entity: Entity) -> bool {
    let Some(vh) = vh_checked(HASH_IS_ENTITY_DEAD) else {
        return false;
    };
    unsafe { read_bool(vh.invoke_native_raw(HASH_IS_ENTITY_DEAD, &push_entity(entity))) }
}

pub fn get_entity_coords(entity: Entity, alive: bool) -> Option<ScrVector3> {
    let vh = vh_checked(HASH_GET_ENTITY_COORDS)?;
    let [a, b] = push_entity(entity);
    unsafe {
        let res = vh.invoke_native_raw(HASH_GET_ENTITY_COORDS, &[a, b, alive as u64]);
        if res.is_null() {
            None
        } else {
            Some(read_vec3_as_scr(res))
        }
    }
}

pub fn get_ped_bone_coords(
    ped: Ped,
    bone_id: i32,
    offset_x: f32,
    offset_y: f32,
    offset_z: f32,
) -> Option<ScrVector3> {
    let vh = vh_checked(HASH_GET_PED_BONE_COORDS)?;
    let [a, b] = push_entity(ped);
    unsafe {
        let res = vh.invoke_native_raw(
            HASH_GET_PED_BONE_COORDS,
            &[
                a,
                b,
                bone_id as u64,
                offset_x.to_bits() as u64,
                offset_y.to_bits() as u64,
                offset_z.to_bits() as u64,
            ],
        );
        if res.is_null() {
            None
        } else {
            Some(read_vec3_as_scr(res))
        }
    }
}

pub fn get_world_position_of_entity_bone(entity: Entity, bone_index: i32) -> Option<ScrVector3> {
    let vh = vh_checked(HASH_GET_WORLD_POSITION_OF_ENTITY_BONE)?;
    let [a, b] = push_entity(entity);
    unsafe {
        let res = vh.invoke_native_raw(
            HASH_GET_WORLD_POSITION_OF_ENTITY_BONE,
            &[a, b, bone_index as u64],
        );
        if res.is_null() {
            None
        } else {
            Some(read_vec3_as_scr(res))
        }
    }
}

/// Verified via `0x3C09B00`: takes `(Entity, uint32_t boneNameHash)` and returns bone index (`-1` if not found).
pub fn get_entity_bone_index_by_name(entity: Entity, bone_name_hash: Hash) -> i32 {
    let Some(vh) = vh_checked(HASH_GET_ENTITY_BONE_INDEX_BY_NAME) else {
        return -1;
    };
    let [a, b] = push_entity(entity);
    unsafe {
        read_i32(vh.invoke_native_raw(
            HASH_GET_ENTITY_BONE_INDEX_BY_NAME,
            &[a, b, bone_name_hash as u64],
        ))
    }
}

pub fn is_gameplay_cam_rendering() -> bool {
    let Some(vh) = vh_checked(HASH_IS_GAMEPLAY_CAM_RENDERING) else {
        return true;
    };
    unsafe { read_bool(vh.invoke_native_raw(HASH_IS_GAMEPLAY_CAM_RENDERING, &[])) }
}

pub fn is_cinematic_cam_rendering() -> bool {
    let Some(vh) = vh_checked(HASH_IS_CINEMATIC_CAM_RENDERING) else {
        return false;
    };
    unsafe { read_bool(vh.invoke_native_raw(HASH_IS_CINEMATIC_CAM_RENDERING, &[])) }
}

#[inline]
pub fn should_show_world_hud(gameplay_cam: bool, cinematic_cam: bool) -> bool {
    gameplay_cam || cinematic_cam
}

pub fn is_live_world_cam_rendering() -> bool {
    if is_gameplay_cam_rendering() {
        return true;
    }
    should_show_world_hud(false, is_cinematic_cam_rendering())
}

pub fn is_ped_in_any_vehicle(ped: Ped, at_get_in: bool) -> bool {
    let Some(vh) = vh_checked(HASH_IS_PED_IN_ANY_VEHICLE) else {
        return false;
    };
    let [a, b] = push_entity(ped);
    unsafe {
        read_bool(vh.invoke_native_raw(HASH_IS_PED_IN_ANY_VEHICLE, &[a, b, at_get_in as u64, 0, 0]))
    }
}

/// Raw wrapper for `GET_PED_NEARBY_PEDS(ped, sizeAndPedsPtr, ignore)`.
///
/// # Safety
/// `size_and_peds` must point to a valid RAGE script array buffer.
pub unsafe fn get_ped_nearby_peds(ped: Ped, size_and_peds: *mut u64, ignore: i32) -> i32 {
    let Some(vh) = vh_checked(HASH_GET_PED_NEARBY_PEDS) else {
        return 0;
    };
    let [a, b] = push_entity(ped);
    read_i32(vh.invoke_native_raw(
        HASH_GET_PED_NEARBY_PEDS,
        &[a, b, size_and_peds as u64, ignore as u64],
    ))
}

#[allow(clippy::too_many_arguments)]
pub fn get_closest_ped(
    x: f32,
    y: f32,
    z: f32,
    radius: f32,
    p4: bool,
    p5: bool,
    p7: bool,
    p8: bool,
    ped_type: i32,
) -> Option<Ped> {
    let vh = vh_checked(HASH_GET_CLOSEST_PED)?;
    let [v0, v1] = push_vec3(Vector3::new(x, y, z));
    let mut out = Entity::NONE;
    unsafe {
        let ok = read_bool(vh.invoke_native_raw(
            HASH_GET_CLOSEST_PED,
            &[
                v0,
                v1,
                radius.to_bits() as u64,
                p4 as u64,
                p5 as u64,
                (&mut out as *mut Entity) as u64,
                p7 as u64,
                p8 as u64,
                ped_type as u64,
                0,
            ],
        ));
        if ok && out.is_valid() {
            Some(out)
        } else {
            None
        }
    }
}

// ---- 相机 / 投影 / 遮挡 ----

pub fn get_final_rendered_cam_coord() -> Option<ScrVector3> {
    let vh = vh_checked(HASH_GET_FINAL_RENDERED_CAM_COORD)?;
    unsafe {
        let res = vh.invoke_native_raw(HASH_GET_FINAL_RENDERED_CAM_COORD, &[]);
        if res.is_null() {
            None
        } else {
            Some(read_vec3_as_scr(res))
        }
    }
}

pub fn get_screen_coord_from_world_coord(
    world_x: f32,
    world_y: f32,
    world_z: f32,
) -> Option<(f32, f32)> {
    let vh = vh_checked(HASH_GET_SCREEN_COORD_FROM_WORLD_COORD)?;
    let [v0, v1] = push_vec3(Vector3::new(world_x, world_y, world_z));
    let mut sx: f32 = 0.0;
    let mut sy: f32 = 0.0;
    unsafe {
        let ok = read_bool(vh.invoke_native_raw(
            HASH_GET_SCREEN_COORD_FROM_WORLD_COORD,
            &[
                v0,
                v1,
                (&mut sx as *mut f32) as u64,
                (&mut sy as *mut f32) as u64,
            ],
        ));
        if ok {
            Some((sx, sy))
        } else {
            None
        }
    }
}

pub fn has_entity_clear_los_to_entity(entity1: Entity, entity2: Entity, trace_type: i32) -> bool {
    let Some(vh) = vh_checked(HASH_HAS_ENTITY_CLEAR_LOS_TO_ENTITY) else {
        return false;
    };
    let [a1, b1] = push_entity(entity1);
    let [a2, b2] = push_entity(entity2);
    unsafe {
        read_bool(vh.invoke_native_raw(
            HASH_HAS_ENTITY_CLEAR_LOS_TO_ENTITY,
            &[a1, b1, a2, b2, trace_type as u64, 0],
        ))
    }
}

// ---- 音频 / 电台 / 音乐 ----

pub fn get_player_radio_station_index() -> i32 {
    let Some(vh) = vh_checked(HASH_GET_PLAYER_RADIO_STATION_INDEX) else {
        return -1;
    };
    unsafe { read_i32(vh.invoke_native_raw(HASH_GET_PLAYER_RADIO_STATION_INDEX, &[])) }
}

pub fn get_radio_station_name(radio_station: i32) -> Hash {
    let Some(vh) = vh_checked(HASH_GET_RADIO_STATION_NAME) else {
        return 0;
    };
    unsafe { read_u32(vh.invoke_native_raw(HASH_GET_RADIO_STATION_NAME, &[radio_station as u64])) }
}

pub fn get_player_radio_station_genre() -> i32 {
    let Some(vh) = vh_checked(HASH_GET_PLAYER_RADIO_STATION_GENRE) else {
        return -1;
    };
    unsafe { read_i32(vh.invoke_native_raw(HASH_GET_PLAYER_RADIO_STATION_GENRE, &[])) }
}

pub fn audio_is_music_playing() -> bool {
    let Some(vh) = vh_checked(HASH_AUDIO_IS_MUSIC_PLAYING) else {
        return false;
    };
    unsafe { read_bool(vh.invoke_native_raw(HASH_AUDIO_IS_MUSIC_PLAYING, &[])) }
}

pub fn get_music_playtime() -> i32 {
    let Some(vh) = vh_checked(HASH_GET_MUSIC_PLAYTIME) else {
        return 0;
    };
    unsafe { read_i32(vh.invoke_native_raw(HASH_GET_MUSIC_PLAYTIME, &[])) }
}

pub fn does_player_veh_have_radio() -> bool {
    let Some(vh) = vh_checked(HASH_DOES_PLAYER_VEH_HAVE_RADIO) else {
        return false;
    };
    unsafe { read_bool(vh.invoke_native_raw(HASH_DOES_PLAYER_VEH_HAVE_RADIO, &[])) }
}

pub fn is_radio_retuning() -> bool {
    let Some(vh) = vh_checked(HASH_IS_RADIO_RETUNING) else {
        return false;
    };
    unsafe { read_bool(vh.invoke_native_raw(HASH_IS_RADIO_RETUNING, &[])) }
}

// ---- 语音 ----

pub fn is_any_speech_playing(ped: Ped) -> bool {
    let Some(vh) = vh_checked(HASH_IS_ANY_SPEECH_PLAYING) else {
        return false;
    };
    let [a, b] = push_entity(ped);
    unsafe { read_bool(vh.invoke_native_raw(HASH_IS_ANY_SPEECH_PLAYING, &[a, b])) }
}

pub fn is_ambient_speech_playing(ped: Ped) -> bool {
    let Some(vh) = vh_checked(HASH_IS_AMBIENT_SPEECH_PLAYING) else {
        return false;
    };
    let [a, b] = push_entity(ped);
    unsafe { read_bool(vh.invoke_native_raw(HASH_IS_AMBIENT_SPEECH_PLAYING, &[a, b])) }
}

pub fn is_scripted_speech_playing(ped: Ped) -> bool {
    let Some(vh) = vh_checked(HASH_IS_SCRIPTED_SPEECH_PLAYING) else {
        return false;
    };
    let [a, b] = push_entity(ped);
    unsafe { read_bool(vh.invoke_native_raw(HASH_IS_SCRIPTED_SPEECH_PLAYING, &[a, b])) }
}

pub fn get_last_played_speech_for_ped(ped: Ped) -> Hash {
    let Some(vh) = vh_checked(HASH__GET_LAST_PLAYED_SPEECH_FOR_PED) else {
        return 0;
    };
    let [a, b] = push_entity(ped);
    unsafe { read_u32(vh.invoke_native_raw(HASH__GET_LAST_PLAYED_SPEECH_FOR_PED, &[a, b])) }
}

/// Verified via `0x4BF3B80`: returns 64-bit RAGE9 voice object handle/pointer.
pub fn get_ambient_voice_name_hash(ped: Ped) -> u64 {
    let Some(vh) = vh_checked(HASH_GET_AMBIENT_VOICE_NAME_HASH) else {
        return 0;
    };
    let [a, b] = push_entity(ped);
    unsafe {
        let res = vh.invoke_native_raw(HASH_GET_AMBIENT_VOICE_NAME_HASH, &[a, b]);
        if res.is_null() {
            0
        } else {
            *res
        }
    }
}

// ---- 通缉 / 警频 ----

pub fn try_get_player_wanted_level(ped: Ped) -> Option<i32> {
    let vh = vh_checked(HASH_GET_PLAYER_WANTED_LEVEL)?;
    unsafe {
        vh.invoke_native_raw(HASH_GET_PLAYER_WANTED_LEVEL, &push_entity(ped))
            .as_ref()
            .map(|&level| level as i32)
    }
}

pub fn get_player_wanted_level(ped: Ped) -> i32 {
    try_get_player_wanted_level(ped).unwrap_or_default()
}

pub fn get_wanted_score(player: i32) -> i32 {
    let Some(vh) = vh_checked(HASH_GET_WANTED_SCORE) else {
        return 0;
    };
    unsafe { read_i32(vh.invoke_native_raw(HASH_GET_WANTED_SCORE, &[player as u64])) }
}

pub fn get_crime_dispatch_type_for_player(ped: Ped, p1: i32, p2: bool) -> u32 {
    let Some(vh) = vh_checked(HASH__GET_CRIME_DISPATCH_TYPE_FOR_PLAYER) else {
        return 0;
    };
    let [a, b] = push_entity(ped);
    unsafe {
        read_u32(vh.invoke_native_raw(
            HASH__GET_CRIME_DISPATCH_TYPE_FOR_PLAYER,
            &[a, b, p1 as u64, p2 as u64],
        ))
    }
}

pub fn cancel_all_police_reports() {
    let Some(vh) = vh_checked(HASH_CANCEL_ALL_POLICE_REPORTS) else {
        return;
    };
    unsafe {
        let _ = vh.invoke_native_raw(HASH_CANCEL_ALL_POLICE_REPORTS, &[]);
    }
}

// ---- 游戏设置 / UI 状态 ----

pub fn is_screen_faded_out() -> bool {
    let Some(vh) = vh_checked(HASH_IS_SCREEN_FADED_OUT) else {
        return false;
    };
    unsafe { read_bool(vh.invoke_native_raw(HASH_IS_SCREEN_FADED_OUT, &[])) }
}

pub fn is_screen_fading_out() -> bool {
    let Some(vh) = vh_checked(HASH_IS_SCREEN_FADING_OUT) else {
        return false;
    };
    unsafe { read_bool(vh.invoke_native_raw(HASH_IS_SCREEN_FADING_OUT, &[])) }
}

pub fn enable_movie_subtitles(toggle: bool) {
    let Some(vh) = vh_checked(HASH_ENABLE_MOVIE_SUBTITLES) else {
        return;
    };
    unsafe {
        let _ = vh.invoke_native_raw(HASH_ENABLE_MOVIE_SUBTITLES, &[toggle as u64]);
    }
}

#[cfg(test)]
mod tests {
    use super::should_show_world_hud;

    #[test]
    fn cinematic_cam_keeps_world_hud_visible_while_cutscene_hides_it() {
        assert!(should_show_world_hud(true, false));
        assert!(should_show_world_hud(false, true));
        assert!(should_show_world_hud(true, true));
        assert!(!should_show_world_hud(false, false));
    }
}
