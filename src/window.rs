/* window.rs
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

use std::cell::{OnceCell, RefCell};

use adw::subclass::prelude::*;
use gtk::prelude::*;
use gtk::{gio, glib};

use crate::Feed;

const SAMPLE_FEEDS: &[(&str, &str)] = &[
    ("This Week in GNOME", "https://thisweek.gnome.org/index.xml"),
    ("LWN.net Headlines", "https://lwn.net/headlines/newrss"),
    ("Hacker News", "https://hnrss.org/frontpage"),
    ("From the Architect", "https://fromthearchitect.dev/index.xml"),
];

mod imp {
    use super::*;

    use std::sync::OnceLock;

    use glib::subclass::Signal;

    #[derive(Debug, Default, gtk::CompositeTemplate, glib::Properties)]
    #[properties(wrapper_type = super::GazetteWindow)]
    #[template(resource = "/io/github/fromthearchitect/gazette/window.ui")]
    pub struct GazetteWindow {
        #[template_child]
        pub split_view: TemplateChild<adw::NavigationSplitView>,
        #[template_child]
        pub feed_list: TemplateChild<gtk::ListBox>,
        #[template_child]
        pub placeholder: TemplateChild<adw::StatusPage>,

        pub feeds: OnceCell<gio::ListStore>,
        #[property(get, set, nullable)]
        pub selected_feed: RefCell<Option<Feed>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for GazetteWindow {
        const NAME: &'static str = "GazetteWindow";
        type Type = super::GazetteWindow;
        type ParentType = adw::ApplicationWindow;

        fn class_init(klass: &mut Self::Class) {
            klass.bind_template();
        }

        fn instance_init(obj: &glib::subclass::InitializingObject<Self>) {
            obj.init_template();
        }
    }

    #[glib::derived_properties]
    impl ObjectImpl for GazetteWindow {
        fn signals() -> &'static [Signal] {
            static SIGNALS: OnceLock<Vec<Signal>> = OnceLock::new();
            SIGNALS.get_or_init(|| {
                vec![Signal::builder("feed-selected")
                    .param_types([Feed::static_type()])
                    .build()]
            })
        }

        fn constructed(&self) {
            self.parent_constructed();

            let store = gio::ListStore::new::<Feed>();
            for (name, uri) in SAMPLE_FEEDS {
                let feed = Feed::new(name, uri);

                // Reacting to items-updated is a separate job from fetching
                // them — the fetch (wired below, on feed-selected) never
                // logs directly, it just calls `feed.set_items(...)`.
                feed.connect_closure(
                    "items-updated",
                    false,
                    glib::closure_local!(move |feed: Feed| {
                        let items = feed.items();
                        eprintln!("{}: {} items", feed.name(), items.len());
                        for item in items.iter().take(3) {
                            eprintln!("  - {}", item.title);
                        }
                    }),
                );

                store.append(&feed);
            }
            self.feeds.set(store.clone()).expect("feeds set once");

            self.feed_list.bind_model(Some(&store), |item| {
                let feed = item.downcast_ref::<Feed>().expect("item is a Feed");
                let label_text = if feed.unread_count() > 0 {
                    format!("{} ({})", feed.name(), feed.unread_count())
                } else {
                    feed.name()
                };
                gtk::Label::builder()
                    .label(&label_text)
                    .halign(gtk::Align::Start)
                    .margin_start(12)
                    .margin_end(12)
                    .margin_top(6)
                    .margin_bottom(6)
                    .build()
                    .upcast()
            });

            let obj = self.obj();

            self.feed_list.connect_row_selected(glib::clone!(
                #[weak]
                obj,
                move |_, row| {
                    let feed = row
                        .and_then(|row| row.index().try_into().ok())
                        .and_then(|i: u32| obj.imp().feeds.get().unwrap().item(i))
                        .and_downcast::<Feed>();

                    obj.set_selected_feed(feed.as_ref());

                    if let Some(feed) = feed {
                        obj.emit_by_name::<()>("feed-selected", &[&feed]);
                    }
                }
            ));

            // The placeholder is a pure view of the selected feed (or the
            // empty state) — bound once, here, not rebuilt per selection.
            obj.bind_property("selected-feed", &*self.placeholder, "title")
                .transform_to(|_, feed: Option<Feed>| {
                    Some(feed.map_or_else(
                        || "No Feed Selected".to_string(),
                        |feed| feed.name(),
                    ))
                })
                .sync_create()
                .build();

            obj.bind_property("selected-feed", &*self.placeholder, "description")
                .transform_to(|_, feed: Option<Feed>| {
                    Some(feed.map_or_else(
                        || "Select a feed from the sidebar to see its articles.".to_string(),
                        |feed| feed.uri(),
                    ))
                })
                .sync_create()
                .build();

            // feed-selected is the seam Chapter 7 joins an async fetcher
            // onto: selecting a feed now fetches it for real.
            obj.connect_closure(
                "feed-selected",
                false,
                glib::closure_local!(move |window: &super::GazetteWindow, feed: Feed| {
                    eprintln!("feed selected: {} ({})", feed.name(), feed.uri());

                    // The GLib executor owns `feed` and `window`; the Tokio
                    // executor (below) only ever sees the URI string it
                    // needs to fetch. Neither side touches the other's
                    // objects directly — the `.await` on the join handle is
                    // the only crossing.
                    let tokio_handle = window
                        .application()
                        .and_downcast::<crate::application::GazetteApplication>()
                        .expect("window has a GazetteApplication")
                        .tokio_handle();
                    let uri = feed.uri();

                    glib::MainContext::default().spawn_local(async move {
                        let result = tokio_handle
                            .spawn(async move { crate::fetch::fetch_feed(&uri).await })
                            .await;

                        match result {
                            Ok(Ok(items)) => feed.set_items(items),
                            Ok(Err(fetch_err)) => {
                                eprintln!("fetch failed for {}: {fetch_err}", feed.name());
                            }
                            Err(join_err) => {
                                eprintln!(
                                    "fetch task for {} did not complete: {join_err}",
                                    feed.name()
                                );
                            }
                        }
                    });
                }),
            );
        }
    }

    impl WidgetImpl for GazetteWindow {}
    impl WindowImpl for GazetteWindow {}
    impl ApplicationWindowImpl for GazetteWindow {}
    impl AdwApplicationWindowImpl for GazetteWindow {}
}

glib::wrapper! {
    pub struct GazetteWindow(ObjectSubclass<imp::GazetteWindow>)
        @extends gtk::Widget, gtk::Window, gtk::ApplicationWindow, adw::ApplicationWindow,
        @implements gio::ActionGroup, gio::ActionMap, gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget, gtk::Native, gtk::Root, gtk::ShortcutManager;
}

impl GazetteWindow {
    pub fn new<P: IsA<gtk::Application>>(application: &P) -> Self {
        glib::Object::builder()
            .property("application", application)
            .build()
    }
}
