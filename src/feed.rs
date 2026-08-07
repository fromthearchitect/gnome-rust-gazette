/* feed.rs
 *
 * Copyright 2026 Unknown
 *
 * This program is free software: you can redistribute it and/or modify
 * it under the terms of the GNU General Public License as published by
 * the Free Software Foundation, either version 3 of the License, or
 * (at your option) any later version.
 *
 * This program is distributed in the hope that it will be useful,
 * but WITHOUT ANY WARRANTY; without even the implied warranty of
 * MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
 * GNU General Public License for more details.
 *
 * You should have received a copy of the GNU General Public License
 * along with this program.  If not, see <https://www.gnu.org/licenses/>.
 *
 * SPDX-License-Identifier: GPL-3.0-or-later
 */

use gtk::glib;
use gtk::glib::Properties;
use gtk::prelude::*;
use gtk::subclass::prelude::*;
use std::cell::{Cell, RefCell};

use crate::fetch::FeedItem;

mod imp {
    use super::*;

    use std::sync::OnceLock;

    use glib::subclass::Signal;

    #[derive(Debug, Default, Properties)]
    #[properties(wrapper_type = super::Feed)]
    pub struct Feed {
        #[property(get, set)]
        pub name: RefCell<String>,
        #[property(get, set)]
        pub uri: RefCell<String>,
        #[property(get, set)]
        pub unread_count: Cell<u32>,

        // Plain data, not a property: `Vec<FeedItem>` has no `glib::Value`
        // mapping, and nothing outside this module needs to bind to it
        // directly. `items()` and `set_items()` are the accessors.
        pub items: RefCell<Vec<FeedItem>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for Feed {
        const NAME: &'static str = "GazetteFeed";
        type Type = super::Feed;
    }

    #[glib::derived_properties]
    impl ObjectImpl for Feed {
        fn signals() -> &'static [Signal] {
            static SIGNALS: OnceLock<Vec<Signal>> = OnceLock::new();
            SIGNALS.get_or_init(|| vec![Signal::builder("items-updated").build()])
        }
    }
}

glib::wrapper! {
    pub struct Feed(ObjectSubclass<imp::Feed>);
}

impl Feed {
    pub fn new(name: &str, uri: &str) -> Self {
        glib::Object::builder()
            .property("name", name)
            .property("uri", uri)
            .build()
    }

    pub fn items(&self) -> Vec<FeedItem> {
        self.imp().items.borrow().clone()
    }

    /// Replaces this feed's items and emits `items-updated`. The count
    /// crossing over from a real fetch is what makes `unread-count` real
    /// too, rather than the placeholder zero every sample feed starts with.
    pub fn set_items(&self, items: Vec<FeedItem>) {
        self.set_unread_count(items.len() as u32);
        self.imp().items.replace(items);
        self.emit_by_name::<()>("items-updated", &[]);
    }
}
