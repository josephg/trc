//! Ported to Rust and changed from LLVM 20.1.2, llvm/lib/MCA/HardwareUnits/LSUnit.cpp and LSUnit.h.
//! Part of the LLVM Project, under the Apache License v2.0 with LLVM Exceptions, see LICENSE-LLVM.txt and NOTICE.
//! SPDX-License-Identifier: Apache-2.0 WITH LLVM-exception
//!
//! The queues of loads and stores, and which of them may pass which.

use std::collections::BTreeMap;

/// Of loads or stores that wait for the same.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct GroupId(u32);

#[derive(Default)]
struct Group {
    before: u32,
    before_running: u32,
    before_done: u32,
    /// These may start once all of this group have started.
    after_start: Vec<GroupId>,
    /// These may start once all of this group are done.
    after_end: Vec<GroupId>,
    instructions: u32,
    running: u32,
    done: u32,
}

impl Group {
    fn is_waiting(&self) -> bool {
        self.before > self.before_running + self.before_done
    }

    fn is_pending(&self) -> bool {
        self.before_running > 0 && self.before_running + self.before_done == self.before
    }

    fn is_ready(&self) -> bool {
        self.before_done == self.before
    }

    fn is_running(&self) -> bool {
        self.running > 0 && self.running == self.instructions - self.done
    }

    fn is_done(&self) -> bool {
        self.instructions == self.done
    }

    fn one_before_done(&mut self) {
        self.before_running -= 1;
        self.before_done += 1;
    }
}

/// What an instruction does with memory.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct Access {
    pub loads: bool,
    pub stores: bool,
    /// No later load passes it (`lfence`, `mfence`).
    pub load_barrier: bool,
    /// No later store passes it (`sfence`, `mfence`).
    pub store_barrier: bool,
}

impl Access {
    pub fn any(self) -> bool {
        self.loads || self.stores
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum QueueFull {
    Loads,
    Stores,
}

struct Queue {
    /// None: no limit.
    size: Option<u32>,
    used: u32,
}

impl Queue {
    fn is_full(&self) -> bool {
        self.size == Some(self.used)
    }
}

pub struct LoadStore {
    loads: Queue,
    stores: Queue,
    /// A store starts after all stores before it, as in llvm-mca. In truth only their way into the cache is in order.
    stores_in_order: bool,
    groups: BTreeMap<GroupId, Group>,
    next: u32,
    load: Option<GroupId>,
    load_barrier: Option<GroupId>,
    store: Option<GroupId>,
    store_barrier: Option<GroupId>,
}

impl LoadStore {
    pub fn new(loads: Option<u32>, stores: Option<u32>, stores_in_order: bool) -> LoadStore {
        LoadStore {
            loads: Queue { size: loads, used: 0 },
            stores: Queue { size: stores, used: 0 },
            stores_in_order,
            groups: BTreeMap::new(),
            next: 0,
            load: None,
            load_barrier: None,
            store: None,
            store_barrier: None,
        }
    }

    pub fn full(&self, access: Access) -> Option<QueueFull> {
        if access.loads && self.loads.is_full() {
            Some(QueueFull::Loads)
        } else if access.stores && self.stores.is_full() {
            Some(QueueFull::Stores)
        } else {
            None
        }
    }

    fn create(&mut self) -> GroupId {
        let id = GroupId(self.next);
        self.next += 1;
        self.groups.insert(id, Group { instructions: 1, ..Group::default() });
        id
    }

    /// `after` waits for `before`, for its end or only for its start.
    fn order(&mut self, before: Option<GroupId>, after: GroupId, end: bool) {
        let Some(id) = before else { return };
        let group = self.groups.get_mut(&id).expect("groups that are done are forgotten");
        let is_running = group.is_running();
        if !end && is_running {
            return;
        }
        if end {
            &mut group.after_end
        } else {
            &mut group.after_start
        }
        .push(after);
        let later = self.groups.get_mut(&after).expect("it was just made");
        later.before += 1;
        if is_running {
            later.before_running += 1;
        }
    }

    pub fn dispatch(&mut self, access: Access) -> GroupId {
        self.loads.used += access.loads as u32;
        self.stores.used += access.stores as u32;
        let last_load = self.load.max(self.load_barrier);
        if access.stores {
            let new = self.create();
            self.order(self.load.filter(|_| self.stores_in_order).max(self.load_barrier), new, false);
            self.order(self.store_barrier, new, true);
            if self.store != self.store_barrier && self.stores_in_order {
                self.order(self.store, new, false);
            }
            self.store = Some(new);
            if access.store_barrier {
                self.store_barrier = Some(new);
            }
            if access.loads {
                self.load = Some(new);
                if access.load_barrier {
                    self.load_barrier = Some(new);
                }
            }
            return new;
        }
        if let Some(id) = last_load {
            let group = self.groups.get_mut(&id).expect("groups that are done are forgotten");
            let joins =
                !access.load_barrier && self.load_barrier != last_load && Some(id) > self.store && !group.is_running();
            if joins {
                group.instructions += 1;
                return id;
            }
        }
        let new = self.create();
        self.order(
            if access.load_barrier {
                last_load
            } else {
                self.load_barrier
            },
            new,
            true,
        );
        self.load = Some(new);
        if access.load_barrier {
            self.load_barrier = Some(new);
        }
        new
    }

    fn group(&self, id: GroupId) -> &Group {
        &self.groups[&id]
    }

    pub fn is_ready(&self, id: GroupId) -> bool {
        self.group(id).is_ready()
    }

    pub fn is_pending(&self, id: GroupId) -> bool {
        self.group(id).is_pending()
    }

    pub fn is_waiting(&self, id: GroupId) -> bool {
        self.group(id).is_waiting()
    }

    pub fn has_users(&self, id: GroupId) -> bool {
        let group = self.group(id);
        !group.is_done() && !(group.after_start.is_empty() && group.after_end.is_empty())
    }

    pub fn issued(&mut self, id: GroupId) {
        let group = self.groups.get_mut(&id).expect("it is not done");
        group.running += 1;
        if !group.is_running() {
            return;
        }
        let (after_start, after_end) = (group.after_start.clone(), group.after_end.clone());
        for later in after_start {
            if let Some(group) = self.groups.get_mut(&later) {
                group.before_done += 1;
            }
        }
        for later in after_end {
            if let Some(group) = self.groups.get_mut(&later) {
                group.before_running += 1;
            }
        }
    }

    pub fn executed(&mut self, id: GroupId) {
        let group = self.groups.get_mut(&id).expect("it is not done");
        group.running -= 1;
        group.done += 1;
        if !group.is_done() {
            return;
        }
        let done = self.groups.remove(&id).expect("it was there");
        for later in done.after_end {
            if let Some(group) = self.groups.get_mut(&later) {
                group.one_before_done();
            }
        }
        for current in [&mut self.load, &mut self.load_barrier, &mut self.store, &mut self.store_barrier] {
            if *current == Some(id) {
                *current = None;
            }
        }
    }

    pub fn retired(&mut self, access: Access) {
        self.loads.used -= access.loads as u32;
        self.stores.used -= access.stores as u32;
    }
}
