//! Collection types.
//!
//! Re-exports the collections from `alloc` and provides a small
//! [`HashMap`] implementation on top of a linear-probing hash table.

pub use alloc::collections::*;

use alloc::vec::Vec;
use core::hash::{Hash, Hasher};

const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

struct FnvHasher(u64);

impl Default for FnvHasher {
    fn default() -> Self {
        Self(FNV_OFFSET)
    }
}

impl Hasher for FnvHasher {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.0 ^= b as u64;
            self.0 = self.0.wrapping_mul(FNV_PRIME);
        }
    }
}

fn hash_key<K: Hash>(key: &K) -> usize {
    let mut h = FnvHasher::default();
    key.hash(&mut h);
    h.finish() as usize
}

/// A hash map implemented with an open-addressing linear-probing table.
pub struct HashMap<K, V> {
    buckets: Vec<Option<(K, V)>>,
    len: usize,
}

impl<K, V> HashMap<K, V> {
    /// Creates an empty `HashMap`.
    pub const fn new() -> Self {
        Self {
            buckets: Vec::new(),
            len: 0,
        }
    }

    /// Returns the number of elements in the map.
    pub fn len(&self) -> usize {
        self.len
    }

    /// Returns `true` if the map contains no elements.
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }
}

impl<K: Hash + Eq, V> HashMap<K, V> {
    fn reserve_for_insert(&mut self) {
        if self.buckets.is_empty() {
            self.buckets.resize_with(8, || None);
        } else if (self.len + 1) * 10 > self.buckets.len() * 7 {
            self.grow();
        }
    }

    fn grow(&mut self) {
        let new_cap = self.buckets.len() * 2;
        let old = core::mem::take(&mut self.buckets);
        self.buckets.resize_with(new_cap, || None);
        self.len = 0;
        for (k, v) in old.into_iter().flatten() {
            self.insert(k, v);
        }
    }

    /// Inserts a key-value pair into the map.
    pub fn insert(&mut self, key: K, value: V) -> Option<V> {
        self.reserve_for_insert();
        let mask = self.buckets.len() - 1;
        let mut idx = hash_key(&key) & mask;
        loop {
            match &mut self.buckets[idx] {
                Some((k, v)) => {
                    if *k == key {
                        return Some(core::mem::replace(v, value));
                    }
                }
                slot @ None => {
                    *slot = Some((key, value));
                    self.len += 1;
                    return None;
                }
            }
            idx = (idx + 1) & mask;
        }
    }

    /// Returns a reference to the value corresponding to the key.
    pub fn get(&self, key: &K) -> Option<&V> {
        self.get_key_value(key).map(|(_, v)| v)
    }

    /// Returns a reference to the stored key-value pair.
    pub fn get_key_value(&self, key: &K) -> Option<(&K, &V)> {
        if self.buckets.is_empty() {
            return None;
        }
        let mask = self.buckets.len() - 1;
        let mut idx = hash_key(key) & mask;
        loop {
            match &self.buckets[idx] {
                Some((k, v)) if k == key => return Some((k, v)),
                Some(_) => idx = (idx + 1) & mask,
                None => return None,
            }
        }
    }

    /// Returns a mutable reference to the value corresponding to the key.
    pub fn get_mut(&mut self, key: &K) -> Option<&mut V> {
        if self.buckets.is_empty() {
            return None;
        }
        let mask = self.buckets.len() - 1;
        let mut idx = hash_key(key) & mask;
        let mut found = None;
        loop {
            match &self.buckets[idx] {
                Some((k, _)) if k == key => {
                    found = Some(idx);
                    break;
                }
                Some(_) => idx = (idx + 1) & mask,
                None => return None,
            }
        }
        match &mut self.buckets[found.unwrap()] {
            Some((_, v)) => Some(v),
            None => None,
        }
    }

    /// Returns `true` if the map contains a value for the specified key.
    pub fn contains_key(&self, key: &K) -> bool {
        self.get(key).is_some()
    }

    /// Removes a key from the map, returning the value if the key was present.
    pub fn remove(&mut self, key: &K) -> Option<V> {
        if self.buckets.is_empty() {
            return None;
        }
        let mask = self.buckets.len() - 1;
        let mut idx = hash_key(key) & mask;
        loop {
            match &mut self.buckets[idx] {
                Some((k, _)) if k == key => break,
                Some(_) => idx = (idx + 1) & mask,
                None => return None,
            }
        }
        let removed = self.buckets[idx].take().map(|(_, v)| v);
        self.len -= 1;

        // Re-insert subsequent entries of the probe sequence so that
        // earlier removals do not break lookups.
        let mut idx = (idx + 1) & mask;
        while let Some((k, v)) = self.buckets[idx].take() {
            self.len -= 1;
            self.insert(k, v);
            idx = (idx + 1) & mask;
        }
        removed
    }

    /// Clears the map, removing all key-value pairs.
    pub fn clear(&mut self) {
        self.buckets.clear();
        self.len = 0;
    }

    /// Returns an iterator over the key-value pairs of the map.
    pub fn iter(&self) -> Iter<'_, K, V> {
        Iter {
            inner: self.buckets.iter(),
        }
    }

    /// Returns an iterator over the keys of the map.
    pub fn keys(&self) -> impl Iterator<Item = &K> {
        self.iter().map(|(k, _)| k)
    }

    /// Returns an iterator over the values of the map.
    pub fn values(&self) -> impl Iterator<Item = &V> {
        self.iter().map(|(_, v)| v)
    }

    /// Returns a mutable iterator over the key-value pairs of the map.
    pub fn iter_mut(&mut self) -> IterMut<'_, K, V> {
        IterMut {
            inner: self.buckets.iter_mut(),
        }
    }

    /// Returns a mutable iterator over the values of the map.
    pub fn values_mut(&mut self) -> impl Iterator<Item = &mut V> {
        self.iter_mut().map(|(_, v)| v)
    }
}

impl<K, V> Default for HashMap<K, V> {
    fn default() -> Self {
        Self::new()
    }
}

impl<K: Hash + Eq, V> FromIterator<(K, V)> for HashMap<K, V> {
    fn from_iter<I: IntoIterator<Item = (K, V)>>(iter: I) -> Self {
        let mut map = Self::new();
        for (k, v) in iter {
            map.insert(k, v);
        }
        map
    }
}

/// An iterator over the entries of a [`HashMap`].
pub struct Iter<'a, K, V> {
    inner: core::slice::Iter<'a, Option<(K, V)>>,
}

impl<'a, K, V> Iterator for Iter<'a, K, V> {
    type Item = (&'a K, &'a V);

    fn next(&mut self) -> Option<Self::Item> {
        for slot in &mut self.inner {
            if let Some((k, v)) = slot {
                return Some((k, v));
            }
        }
        None
    }
}

/// A mutable iterator over the entries of a [`HashMap`].
pub struct IterMut<'a, K, V> {
    inner: core::slice::IterMut<'a, Option<(K, V)>>,
}

impl<'a, K, V> Iterator for IterMut<'a, K, V> {
    type Item = (&'a K, &'a mut V);

    fn next(&mut self) -> Option<Self::Item> {
        for slot in &mut self.inner {
            if let Some((k, v)) = slot {
                return Some((&*k, v));
            }
        }
        None
    }
}

