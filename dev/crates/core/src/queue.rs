use crate::model::Track;
use rand::seq::SliceRandom;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Repeat {
    #[default]
    Off,
    All,
    One,
}

impl Repeat {
    pub fn cycle(self) -> Self {
        match self {
            Repeat::Off => Repeat::All,
            Repeat::All => Repeat::One,
            Repeat::One => Repeat::Off,
        }
    }
    pub fn to_str(self) -> &'static str {
        match self {
            Repeat::Off => "off",
            Repeat::All => "all",
            Repeat::One => "one",
        }
    }
    pub fn parse(s: &str) -> Self {
        match s {
            "all" => Repeat::All,
            "one" => Repeat::One,
            _ => Repeat::Off,
        }
    }
}

/// 再生キュー。アプリ側で管理し、プレイヤーには現在の項目だけを渡す。
#[derive(Default, Clone)]
pub struct Queue {
    items: Vec<Track>,
    current: Option<usize>,
    /// シャッフル解除用の元の順序 (id列)。Some の間はシャッフル中。
    original: Option<Vec<i64>>,
    pub repeat: Repeat,
}

impl Queue {
    pub fn items(&self) -> &[Track] {
        &self.items
    }
    pub fn len(&self) -> usize {
        self.items.len()
    }
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
    pub fn current_index(&self) -> Option<usize> {
        self.current
    }
    pub fn current(&self) -> Option<&Track> {
        self.current.and_then(|i| self.items.get(i))
    }
    pub fn shuffled(&self) -> bool {
        self.original.is_some()
    }
    pub fn original_order(&self) -> Option<&Vec<i64>> {
        self.original.as_ref()
    }

    /// 一覧を丸ごとキューに入れ、`start` 番目を現在位置にする。シャッフル状態は維持する。
    pub fn set(&mut self, tracks: Vec<Track>, start: usize) {
        let was_shuffled = self.shuffled();
        self.items = tracks;
        self.original = None;
        self.current = if self.items.is_empty() { None } else { Some(start.min(self.items.len() - 1)) };
        if was_shuffled {
            self.shuffle_on();
        }
    }

    /// 起動時の復元用: シャッフルせずにそのまま置く。
    pub fn restore(&mut self, tracks: Vec<Track>, current: Option<usize>, original: Option<Vec<i64>>) {
        self.items = tracks;
        self.current = current.filter(|&i| i < self.items.len());
        self.original = original;
    }

    pub fn toggle_shuffle(&mut self) {
        if self.shuffled() {
            self.shuffle_off()
        } else {
            self.shuffle_on()
        }
    }

    fn shuffle_on(&mut self) {
        self.original = Some(self.items.iter().map(|t| t.id).collect());
        let cur = self.current().cloned();
        let mut rest: Vec<Track> = std::mem::take(&mut self.items);
        if let Some(c) = &cur {
            if let Some(i) = self.current_pos_in(&rest, c.id) {
                rest.remove(i);
            }
        }
        rest.shuffle(&mut rand::thread_rng());
        if let Some(c) = cur {
            rest.insert(0, c);
            self.current = Some(0);
        }
        self.items = rest;
    }

    fn current_pos_in(&self, v: &[Track], id: i64) -> Option<usize> {
        v.iter().position(|t| t.id == id)
    }

    fn shuffle_off(&mut self) {
        let Some(order) = self.original.take() else { return };
        let cur_id = self.current().map(|t| t.id);
        let pos = |id: i64| order.iter().position(|&o| o == id).unwrap_or(usize::MAX);
        self.items.sort_by_key(|t| pos(t.id));
        self.current = cur_id.and_then(|id| self.items.iter().position(|t| t.id == id));
    }

    pub fn jump(&mut self, index: usize) -> Option<&Track> {
        if index < self.items.len() {
            self.current = Some(index);
        }
        self.current()
    }

    /// 曲が自然に終わったときの次の項目 (リピート考慮)。
    pub fn advance_auto(&mut self) -> Option<&Track> {
        match self.repeat {
            Repeat::One => self.current(),
            _ => self.next(),
        }
    }

    /// 曲が自然に終わったときに次に再生される項目 (キューは動かさない)。
    pub fn peek_auto_next(&self) -> Option<&Track> {
        let cur = self.current?;
        match self.repeat {
            Repeat::One => self.items.get(cur),
            _ if cur + 1 < self.items.len() => self.items.get(cur + 1),
            Repeat::All => self.items.first(),
            Repeat::Off => None,
        }
    }

    /// 手動の「次へ」。リピート1曲でも次の曲へ進む。
    pub fn next(&mut self) -> Option<&Track> {
        let cur = self.current?;
        if cur + 1 < self.items.len() {
            self.current = Some(cur + 1);
        } else if self.repeat != Repeat::Off {
            self.current = Some(0);
        } else {
            return None;
        }
        self.current()
    }

    pub fn prev(&mut self) -> Option<&Track> {
        let cur = self.current?;
        if cur > 0 {
            self.current = Some(cur - 1);
        } else if self.repeat == Repeat::All {
            self.current = Some(self.items.len() - 1);
        }
        self.current()
    }

    pub fn play_next(&mut self, tracks: Vec<Track>) {
        let at = self.current.map(|i| i + 1).unwrap_or(0).min(self.items.len());
        self.insert_at(at, tracks);
    }

    pub fn append(&mut self, tracks: Vec<Track>) {
        let at = self.items.len();
        self.insert_at(at, tracks);
    }

    fn insert_at(&mut self, at: usize, tracks: Vec<Track>) {
        if let Some(o) = &mut self.original {
            o.extend(tracks.iter().map(|t| t.id));
        }
        let n = tracks.len();
        self.items.splice(at..at, tracks);
        match self.current {
            None if !self.items.is_empty() => self.current = Some(0),
            Some(c) if at <= c && n > 0 => self.current = Some(c + n),
            _ => {}
        }
    }

    /// 現在再生中の項目を削除した場合は true (呼び出し側で再生を切り替える)。
    pub fn remove(&mut self, index: usize) -> bool {
        if index >= self.items.len() {
            return false;
        }
        let t = self.items.remove(index);
        if let Some(o) = &mut self.original {
            o.retain(|&id| id != t.id);
        }
        match self.current {
            Some(c) if c == index => {
                if self.items.is_empty() {
                    self.current = None;
                } else if c >= self.items.len() {
                    self.current = Some(self.items.len() - 1);
                }
                true
            }
            Some(c) if c > index => {
                self.current = Some(c - 1);
                false
            }
            _ => false,
        }
    }

    pub fn move_item(&mut self, from: usize, to: usize) {
        if from >= self.items.len() || to >= self.items.len() || from == to {
            return;
        }
        let t = self.items.remove(from);
        self.items.insert(to, t);
        if let Some(c) = self.current {
            self.current = Some(if c == from {
                to
            } else if from < c && to >= c {
                c - 1
            } else if from > c && to <= c {
                c + 1
            } else {
                c
            });
        }
    }

    pub fn clear(&mut self) {
        self.items.clear();
        self.current = None;
        self.original = None;
    }

    /// ライブラリ側の更新 (お気に入りなど) を反映する。
    pub fn refresh_with(&mut self, f: impl Fn(&Track) -> Option<Track>) {
        for t in &mut self.items {
            if let Some(n) = f(t) {
                *t = n;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn t(id: i64) -> Track {
        Track {
            id,
            path: format!("{id}.mp3").into(),
            title: id.to_string(),
            artist: String::new(),
            artist_ids: vec![],
            album: String::new(),
            album_id: None,
            track_no: 0,
            disc_no: 0,
            duration_ms: 1000,
            added_at: 0,
            favorite: false,
            missing: false,
            kind: crate::model::MediaKind::Audio,
            artwork: None,
            search_key: String::new(),
        }
    }
    #[test]
    fn shuffle_roundtrip() {
        let mut q = Queue::default();
        q.set((1..=20).map(t).collect(), 5);
        q.toggle_shuffle();
        assert_eq!(q.current().unwrap().id, 6);
        q.toggle_shuffle();
        assert_eq!(q.items().iter().map(|t| t.id).collect::<Vec<_>>(), (1..=20).collect::<Vec<_>>());
        assert_eq!(q.current().unwrap().id, 6);
    }
    #[test]
    fn repeat_modes() {
        let mut q = Queue::default();
        q.set(vec![t(1), t(2)], 1);
        assert!(q.advance_auto().is_none());
        q.repeat = Repeat::All;
        assert_eq!(q.advance_auto().unwrap().id, 1);
        q.repeat = Repeat::One;
        assert_eq!(q.advance_auto().unwrap().id, 1);
    }
    #[test]
    fn remove_and_move() {
        let mut q = Queue::default();
        q.set((1..=5).map(t).collect(), 2);
        q.move_item(0, 4);
        assert_eq!(q.current().unwrap().id, 3);
        assert!(q.remove(q.current_index().unwrap()));
    }
}
