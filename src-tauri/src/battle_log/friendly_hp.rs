//! HP of the player's ships during a battle, followed the way the game does.

use serde_json::Value;

/// Master ID of 応急修理女神, which restores all HP. The other damage control,
/// 応急修理要員 (42), leaves a fifth.
const REPAIR_GODDESS: i32 = 43;

/// Escort ships are numbered from here in the attack lists of a combined fleet.
const ESCORT_OFFSET: usize = 6;

/// Rounds of shelling in a response, in the order they are fought.
const SHELLING: [&str; 4] = [
    "api_hougeki1",
    "api_hougeki2",
    "api_hougeki3",
    "api_hougeki",
];

/// `(now, max)` of the player's ships at the start of a battle response.
pub(super) struct FriendlyHp {
    pub(super) main: Vec<(i32, i32)>,
    /// Empty unless a combined fleet is fighting.
    pub(super) escort: Vec<(i32, i32)>,
}

impl FriendlyHp {
    pub(super) fn read(api_data: &Value) -> Self {
        let numbers = |key: &str| -> Vec<i32> {
            api_data
                .get(key)
                .and_then(|value| value.as_array())
                .into_iter()
                .flatten()
                .map(|value| value.as_i64().unwrap_or(0) as i32)
                .collect()
        };
        let pairs = |now: &str, max: &str| numbers(now).into_iter().zip(numbers(max)).collect();
        Self {
            main: pairs("api_f_nowhps", "api_f_maxhps"),
            escort: pairs("api_f_nowhps_combined", "api_f_maxhps_combined"),
        }
    }

    /// Main fleet followed by the escort fleet, without the numbering gap that
    /// a main fleet of fewer than six ships leaves.
    pub(super) fn before(&self) -> Vec<(i32, i32)> {
        self.main.iter().chain(&self.escort).copied().collect()
    }

    /// HP and damage control left after every attack in the response.
    /// `damage_control` lists the items of each ship in the order of `before`.
    ///
    /// The order of the phases only matters to a ship that is saved. A torpedo
    /// phase between two rounds of shelling (combined fleets) is taken last.
    pub(super) fn after(
        &self,
        api_data: &Value,
        damage_control: &[Vec<i32>],
    ) -> (Vec<(i32, i32)>, Vec<Vec<i32>>) {
        let ship = |(position, &(now, max)): (usize, &(i32, i32))| Ship {
            now,
            max,
            afloat: now > 0,
            damage_control: damage_control.get(position).cloned().unwrap_or_default(),
        };
        let ships: Vec<Ship> = self
            .main
            .iter()
            .chain(&self.escort)
            .enumerate()
            .map(ship)
            .collect();
        let mut fleet = Fleet {
            ships,
            main_count: self.main.len(),
        };

        for key in ["api_n_hougeki1", "api_n_hougeki2"] {
            fleet.shelling(api_data.get(key));
        }
        for key in ["api_injection_kouku", "api_kouku", "api_kouku2"] {
            if let Some(kouku) = api_data.get(key) {
                fleet.strike(kouku.get("api_stage3"), 0);
                fleet.strike(kouku.get("api_stage3_combined"), ESCORT_OFFSET);
            }
        }
        fleet.shelling(api_data.get("api_opening_taisen"));
        fleet.strike(api_data.get("api_opening_atack"), 0);
        for key in SHELLING {
            fleet.shelling(api_data.get(key));
        }
        fleet.strike(api_data.get("api_raigeki"), 0);

        fleet
            .ships
            .into_iter()
            .map(|ship| ((ship.now.max(0), ship.max), ship.damage_control))
            .unzip()
    }
}

struct Ship {
    now: i32,
    max: i32,
    afloat: bool,
    /// Master IDs of the items on board, the next one to be used first.
    damage_control: Vec<i32>,
}

impl Ship {
    /// The game uses up one item each time an attack brings a ship to 0.
    fn use_damage_control(&mut self) {
        if !self.afloat || self.now > 0 {
            return;
        }
        if self.damage_control.is_empty() {
            self.afloat = false;
        } else if self.damage_control.remove(0) == REPAIR_GODDESS {
            self.now = self.max;
        } else {
            self.now = self.max / 5;
        }
    }
}

struct Fleet {
    ships: Vec<Ship>,
    main_count: usize,
}

impl Fleet {
    /// Ship with this number in the attack lists.
    fn ship(&mut self, number: usize) -> Option<&mut Ship> {
        let has_escort = self.ships.len() > self.main_count;
        let position = match number {
            _ if number < self.main_count => number,
            _ if has_escort && number >= ESCORT_OFFSET => number - ESCORT_OFFSET + self.main_count,
            _ => return None,
        };
        self.ships.get_mut(position)
    }

    /// One attack: all its hits land before damage control comes into play.
    fn attack(&mut self, hits: &[(usize, i32)]) {
        for &(number, damage) in hits {
            if let Some(ship) = self.ship(number) {
                ship.now -= damage;
            }
        }
        for &(number, _) in hits {
            if let Some(ship) = self.ship(number) {
                ship.use_damage_control();
            }
        }
    }

    /// Air strike or torpedoes: `api_fdam` by ship number from `offset`. The
    /// list may be longer than the fleet.
    fn strike(&mut self, phase: Option<&Value>, offset: usize) {
        let hits: Vec<(usize, i32)> = phase
            .and_then(|phase| phase.get("api_fdam"))
            .and_then(|value| value.as_array())
            .into_iter()
            .flatten()
            .enumerate()
            .map(|(index, damage)| (index + offset, damage_of(damage)))
            .collect();
        self.attack(&hits);
    }

    /// Shelling: a list of attacks, each with its targets and hits. Without
    /// `api_at_eflag` (old recordings) ships 1-6 are the player's.
    fn shelling(&mut self, phase: Option<&Value>) {
        let list = |key: &str| phase?.get(key)?.as_array();
        let (Some(targets), Some(damages)) = (list("api_df_list"), list("api_damage")) else {
            return;
        };
        let by_enemy = list("api_at_eflag");
        for (index, (targets, damages)) in targets.iter().zip(damages).enumerate() {
            let first = match by_enemy {
                Some(flags) if flags.get(index).and_then(Value::as_i64) == Some(1) => 0,
                Some(_) => continue,
                None => 1,
            };
            let (Some(targets), Some(damages)) = (targets.as_array(), damages.as_array()) else {
                continue;
            };
            let hits: Vec<(usize, i32)> = targets
                .iter()
                .zip(damages)
                .filter_map(|(target, damage)| {
                    let number = usize::try_from(target.as_i64()? - first).ok()?;
                    (by_enemy.is_some() || number < ESCORT_OFFSET)
                        .then(|| (number, damage_of(damage)))
                })
                .collect();
            self.attack(&hits);
        }
    }
}

/// Fractions are display flags, and -1 stands for no attack.
fn damage_of(value: &Value) -> i32 {
    (value.as_f64().unwrap_or(0.0) as i32).max(0)
}
