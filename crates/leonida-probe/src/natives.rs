//! Cross-platform RAGE Native IDs (GTA VI build 1794606036), argument packing, and `RuntimeHost` wrappers.
//!
//! `scripts/gen_natives.py` converts selected names and IDs from the [ScriptHook VI NativeDB]
//! via [ViceHook] into Rust constants, retaining the original confidence ratings.
//! The data is licensed under [CC BY 4.0]. See `NOTICE.md` for attribution.
//!
//! [ScriptHook VI NativeDB]: https://github.com/modpapi/scripthook-vi/blob/505c54aa90cecba32b4bcf3b325e5c89a20ca0d6/nativedb/README.md
//! [ViceHook]: https://github.com/0x000NULL/vicehook/blob/496b2150291f2bfaa74271e2d0c8d391a270cc79/data/natives-1794606036.json
//! [CC BY 4.0]: https://creativecommons.org/licenses/by/4.0/

use crate::host::RuntimeHost;
use crate::types::{Entity, Hash, Ped, ScrVector3, Vector3};

#[inline]
pub fn push_entity(e: Entity) -> [u64; 2] {
    [e.a, e.b]
}

#[inline]
pub fn push_vec3(v: Vector3) -> [u64; 2] {
    let c0 = (v.x.to_bits() as u64) | ((v.y.to_bits() as u64) << 32);
    let c1 = v.z.to_bits() as u64;
    [c0, c1]
}

#[inline]
pub fn decode_vec3_as_scr(results: &[u64]) -> Option<ScrVector3> {
    if results.len() < 2 {
        return None;
    }
    let x = f32::from_bits(results[0] as u32);
    let y = f32::from_bits((results[0] >> 32) as u32);
    let z = f32::from_bits(results[1] as u32);
    Some(ScrVector3::new(x, y, z))
}

#[inline]
pub fn decode_entity(results: &[u64]) -> Entity {
    if results.len() < 2 {
        return Entity::NONE;
    }
    Entity {
        a: results[0],
        b: results[1],
    }
}

#[inline]
pub fn decode_bool(results: &[u64]) -> bool {
    !results.is_empty() && (results[0] as i32) != 0
}

#[inline]
pub fn decode_i32(results: &[u64]) -> i32 {
    if results.is_empty() {
        0
    } else {
        results[0] as i32
    }
}

#[inline]
pub fn decode_u32(results: &[u64]) -> u32 {
    if results.is_empty() {
        0
    } else {
        results[0] as u32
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
/// `MISC::GET_GAME_TIMER` (confidence `corroborated`)
pub const HASH_GET_GAME_TIMER: u64 = 0x582C0998B0981713;
// END GENERATED NATIVE IDS

#[inline]
fn invoke<const N: usize>(host: &dyn RuntimeHost, hash: u64, args: &[u64]) -> Option<[u64; N]> {
    if !host.native_exists(hash) {
        return None;
    }
    let mut results = [0u64; N];
    let n = unsafe { host.invoke_native(hash, args, &mut results) };
    (n >= N).then_some(results)
}

pub fn player_ped_id(host: &dyn RuntimeHost) -> Option<Ped> {
    let res = invoke::<2>(host, HASH_PLAYER_PED_ID, &[])?;
    Some(decode_entity(&res))
}

pub fn does_entity_exist(host: &dyn RuntimeHost, entity: Entity) -> bool {
    invoke::<1>(host, HASH_DOES_ENTITY_EXIST, &push_entity(entity))
        .is_some_and(|res| decode_bool(&res))
}

pub fn is_entity_dead(host: &dyn RuntimeHost, entity: Entity) -> bool {
    invoke::<1>(host, HASH_IS_ENTITY_DEAD, &push_entity(entity))
        .is_some_and(|res| decode_bool(&res))
}

pub fn get_entity_coords(
    host: &dyn RuntimeHost,
    entity: Entity,
    alive: bool,
) -> Option<ScrVector3> {
    let [a, b] = push_entity(entity);
    let res = invoke::<2>(host, HASH_GET_ENTITY_COORDS, &[a, b, alive as u64])?;
    decode_vec3_as_scr(&res)
}

pub fn get_ped_bone_coords(
    host: &dyn RuntimeHost,
    ped: Ped,
    bone_id: i32,
    offset_x: f32,
    offset_y: f32,
    offset_z: f32,
) -> Option<ScrVector3> {
    let [a, b] = push_entity(ped);
    let res = invoke::<2>(
        host,
        HASH_GET_PED_BONE_COORDS,
        &[
            a,
            b,
            bone_id as u64,
            offset_x.to_bits() as u64,
            offset_y.to_bits() as u64,
            offset_z.to_bits() as u64,
        ],
    )?;
    decode_vec3_as_scr(&res)
}

pub fn get_world_position_of_entity_bone(
    host: &dyn RuntimeHost,
    entity: Entity,
    bone_index: i32,
) -> Option<ScrVector3> {
    let [a, b] = push_entity(entity);
    let res = invoke::<2>(
        host,
        HASH_GET_WORLD_POSITION_OF_ENTITY_BONE,
        &[a, b, bone_index as u64],
    )?;
    decode_vec3_as_scr(&res)
}

pub fn get_entity_bone_index_by_name(
    host: &dyn RuntimeHost,
    entity: Entity,
    bone_name_hash: Hash,
) -> i32 {
    let [a, b] = push_entity(entity);
    invoke::<1>(
        host,
        HASH_GET_ENTITY_BONE_INDEX_BY_NAME,
        &[a, b, bone_name_hash as u64],
    )
    .map_or(-1, |res| decode_i32(&res))
}

pub fn is_gameplay_cam_rendering(host: &dyn RuntimeHost) -> bool {
    invoke::<1>(host, HASH_IS_GAMEPLAY_CAM_RENDERING, &[]).is_none_or(|res| decode_bool(&res))
}

pub fn is_cinematic_cam_rendering(host: &dyn RuntimeHost) -> bool {
    invoke::<1>(host, HASH_IS_CINEMATIC_CAM_RENDERING, &[]).is_some_and(|res| decode_bool(&res))
}

#[inline]
pub fn should_show_world_hud(gameplay_cam: bool, cinematic_cam: bool) -> bool {
    gameplay_cam || cinematic_cam
}

pub fn is_live_world_cam_rendering(host: &dyn RuntimeHost) -> bool {
    if is_gameplay_cam_rendering(host) {
        return true;
    }
    should_show_world_hud(false, is_cinematic_cam_rendering(host))
}

pub fn is_ped_in_any_vehicle(host: &dyn RuntimeHost, ped: Ped, at_get_in: bool) -> bool {
    let [a, b] = push_entity(ped);
    invoke::<1>(
        host,
        HASH_IS_PED_IN_ANY_VEHICLE,
        &[a, b, at_get_in as u64, 0, 0],
    )
    .is_some_and(|res| decode_bool(&res))
}

/// # Safety
/// `size_and_peds` must point to a valid RAGE script array buffer.
pub unsafe fn get_ped_nearby_peds(
    host: &dyn RuntimeHost,
    ped: Ped,
    size_and_peds: *mut u64,
    ignore: i32,
) -> i32 {
    let [a, b] = push_entity(ped);
    invoke::<1>(
        host,
        HASH_GET_PED_NEARBY_PEDS,
        &[a, b, size_and_peds as u64, ignore as u64],
    )
    .map_or(0, |res| decode_i32(&res))
}

#[allow(clippy::too_many_arguments)]
pub fn get_closest_ped(
    host: &dyn RuntimeHost,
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
    let [v0, v1] = push_vec3(Vector3::new(x, y, z));
    let mut out = Entity::NONE;
    let res = invoke::<1>(
        host,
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
    )?;
    if decode_bool(&res) && out.is_valid() {
        Some(out)
    } else {
        None
    }
}

pub fn get_final_rendered_cam_coord(host: &dyn RuntimeHost) -> Option<ScrVector3> {
    let res = invoke::<2>(host, HASH_GET_FINAL_RENDERED_CAM_COORD, &[])?;
    decode_vec3_as_scr(&res)
}

pub fn get_screen_coord_from_world_coord(
    host: &dyn RuntimeHost,
    world_x: f32,
    world_y: f32,
    world_z: f32,
) -> Option<(f32, f32)> {
    let [v0, v1] = push_vec3(Vector3::new(world_x, world_y, world_z));
    let mut sx: f32 = 0.0;
    let mut sy: f32 = 0.0;
    let res = invoke::<1>(
        host,
        HASH_GET_SCREEN_COORD_FROM_WORLD_COORD,
        &[
            v0,
            v1,
            (&mut sx as *mut f32) as u64,
            (&mut sy as *mut f32) as u64,
        ],
    )?;
    decode_bool(&res).then_some((sx, sy))
}

pub fn has_entity_clear_los_to_entity(
    host: &dyn RuntimeHost,
    entity1: Entity,
    entity2: Entity,
    trace_type: i32,
) -> bool {
    let [a1, b1] = push_entity(entity1);
    let [a2, b2] = push_entity(entity2);
    invoke::<1>(
        host,
        HASH_HAS_ENTITY_CLEAR_LOS_TO_ENTITY,
        &[a1, b1, a2, b2, trace_type as u64, 0],
    )
    .is_some_and(|res| decode_bool(&res))
}

pub fn get_player_radio_station_index(host: &dyn RuntimeHost) -> i32 {
    invoke::<1>(host, HASH_GET_PLAYER_RADIO_STATION_INDEX, &[]).map_or(-1, |res| decode_i32(&res))
}

pub fn get_radio_station_name(host: &dyn RuntimeHost, radio_station: i32) -> Hash {
    invoke::<1>(host, HASH_GET_RADIO_STATION_NAME, &[radio_station as u64])
        .map_or(0, |res| decode_u32(&res))
}

pub fn get_player_radio_station_genre(host: &dyn RuntimeHost) -> i32 {
    invoke::<1>(host, HASH_GET_PLAYER_RADIO_STATION_GENRE, &[]).map_or(-1, |res| decode_i32(&res))
}

pub fn audio_is_music_playing(host: &dyn RuntimeHost) -> bool {
    invoke::<1>(host, HASH_AUDIO_IS_MUSIC_PLAYING, &[]).is_some_and(|res| decode_bool(&res))
}

pub fn get_music_playtime(host: &dyn RuntimeHost) -> i32 {
    invoke::<1>(host, HASH_GET_MUSIC_PLAYTIME, &[]).map_or(0, |res| decode_i32(&res))
}

pub fn does_player_veh_have_radio(host: &dyn RuntimeHost) -> bool {
    invoke::<1>(host, HASH_DOES_PLAYER_VEH_HAVE_RADIO, &[]).is_some_and(|res| decode_bool(&res))
}

pub fn is_radio_retuning(host: &dyn RuntimeHost) -> bool {
    invoke::<1>(host, HASH_IS_RADIO_RETUNING, &[]).is_some_and(|res| decode_bool(&res))
}

pub fn is_any_speech_playing(host: &dyn RuntimeHost, ped: Ped) -> bool {
    invoke::<1>(host, HASH_IS_ANY_SPEECH_PLAYING, &push_entity(ped))
        .is_some_and(|res| decode_bool(&res))
}

pub fn is_ambient_speech_playing(host: &dyn RuntimeHost, ped: Ped) -> bool {
    invoke::<1>(host, HASH_IS_AMBIENT_SPEECH_PLAYING, &push_entity(ped))
        .is_some_and(|res| decode_bool(&res))
}

pub fn is_scripted_speech_playing(host: &dyn RuntimeHost, ped: Ped) -> bool {
    invoke::<1>(host, HASH_IS_SCRIPTED_SPEECH_PLAYING, &push_entity(ped))
        .is_some_and(|res| decode_bool(&res))
}

pub fn get_last_played_speech_for_ped(host: &dyn RuntimeHost, ped: Ped) -> Hash {
    invoke::<1>(
        host,
        HASH__GET_LAST_PLAYED_SPEECH_FOR_PED,
        &push_entity(ped),
    )
    .map_or(0, |res| decode_u32(&res))
}

pub fn get_ambient_voice_name_hash(host: &dyn RuntimeHost, ped: Ped) -> u64 {
    invoke::<1>(host, HASH_GET_AMBIENT_VOICE_NAME_HASH, &push_entity(ped)).map_or(0, |res| res[0])
}

pub fn try_get_player_wanted_level(host: &dyn RuntimeHost, ped: Ped) -> Option<i32> {
    invoke::<1>(host, HASH_GET_PLAYER_WANTED_LEVEL, &push_entity(ped)).map(|res| decode_i32(&res))
}

pub fn get_player_wanted_level(host: &dyn RuntimeHost, ped: Ped) -> i32 {
    try_get_player_wanted_level(host, ped).unwrap_or_default()
}

pub fn get_wanted_score(host: &dyn RuntimeHost, player: i32) -> i32 {
    invoke::<1>(host, HASH_GET_WANTED_SCORE, &[player as u64]).map_or(0, |res| decode_i32(&res))
}

pub fn get_crime_dispatch_type_for_player(
    host: &dyn RuntimeHost,
    ped: Ped,
    p1: i32,
    p2: bool,
) -> u32 {
    let [a, b] = push_entity(ped);
    invoke::<1>(
        host,
        HASH__GET_CRIME_DISPATCH_TYPE_FOR_PLAYER,
        &[a, b, p1 as u64, p2 as u64],
    )
    .map_or(0, |res| decode_u32(&res))
}

pub fn cancel_all_police_reports(host: &dyn RuntimeHost) {
    let _ = invoke::<0>(host, HASH_CANCEL_ALL_POLICE_REPORTS, &[]);
}

pub fn is_screen_faded_out(host: &dyn RuntimeHost) -> bool {
    invoke::<1>(host, HASH_IS_SCREEN_FADED_OUT, &[]).is_some_and(|res| decode_bool(&res))
}

pub fn is_screen_fading_out(host: &dyn RuntimeHost) -> bool {
    invoke::<1>(host, HASH_IS_SCREEN_FADING_OUT, &[]).is_some_and(|res| decode_bool(&res))
}

pub fn enable_movie_subtitles(host: &dyn RuntimeHost, toggle: bool) {
    let _ = invoke::<0>(host, HASH_ENABLE_MOVIE_SUBTITLES, &[toggle as u64]);
}

pub fn get_game_timer(host: &dyn RuntimeHost) -> Option<u32> {
    invoke::<1>(host, HASH_GET_GAME_TIMER, &[]).map(|res| decode_u32(&res))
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
