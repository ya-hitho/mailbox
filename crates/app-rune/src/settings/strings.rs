//! Localized string constants for the Settings screen.
//!
//! Keep every user-facing sentence here until the app has a translation catalog.

pub const SETTINGS: &str = "Settings";
pub const SECTIONS_NAV: &str = "Settings sections";
pub const SECTIONS_HEADER: &str = "Sections";
pub const DISMISS_STATUS: &str = "Dismiss status";
pub const LOADING: &str = "Loading settings";

pub const SECTION_GENERAL: &str = "General";
pub const SUMMARY_GENERAL: &str = "How Mailbox starts and shows senders on this computer.";
pub const SECTION_APPEARANCE: &str = "Appearance";
pub const SUMMARY_APPEARANCE: &str = "How Mailbox looks on this computer.";
pub const SECTION_COMPOSE: &str = "Compose";
pub const SUMMARY_COMPOSE: &str = "How new messages start, undo send and snippets.";
pub const SECTION_KEYBOARD: &str = "Keyboard";
pub const SUMMARY_KEYBOARD: &str = "These keys run the actions in Mailbox. Built-in keys always stay. To add a key of your own, select an action and press Enter, or point to its row and select +.";
pub const SECTION_ACCOUNTS: &str = "Accounts";
pub const SUMMARY_ACCOUNTS: &str =
    "Your mail stays on this computer, and passwords stay in the system keyring.";
pub const SECTION_IMPORT_EXPORT: &str = "Import and export";
pub const SUMMARY_IMPORT_EXPORT: &str = "Move Mailbox to another computer, or keep a copy";
pub const SECTION_NOTIFICATIONS: &str = "Notifications";
pub const SUMMARY_NOTIFICATIONS: &str = "Mailbox tells you about new mail and bookings.";
pub const SECTION_PRIVACY: &str = "Privacy";
pub const SUMMARY_PRIVACY: &str = "What Mailbox loads from the web when it shows your mail.";
pub const SECTION_BOOKING: &str = "Booking";
pub const SUMMARY_BOOKING: &str = "Link, event types and hours";
pub const SECTION_AI: &str = "AI";
pub const SUMMARY_AI: &str = "Agents that use your mail and calendar";
pub const SECTION_ADVANCED: &str = "Advanced";
pub const SUMMARY_ADVANCED: &str = "Choose how Mailbox loads messages, searches mail and opens your text editor. Changes apply right away.";
pub const SECTION_ABOUT: &str = "About";
pub const SUMMARY_ABOUT: &str = "Version, release notes and source code";

pub const STORAGE_PROFILE: &str = "Profile settings";
pub const STORAGE_DEMO: &str = "Demo, session only";
pub const STORAGE_IN_MEMORY: &str = "No profile, session only";
pub const STORAGE_PROFILE_DESC: &str = "Mailbox saves changes to this profile.";
pub const STORAGE_SESSION_DESC: &str = "Changes last for this session. No profile is open.";
pub const GROUP_PROFILE: &str = "Profile";
pub const ROW_STORAGE: &str = "Storage";

pub const GROUP_EMAIL_LINKS: &str = "Email links";
pub const DEFAULT_EMAIL_APP: &str = "Default email app";
pub const DEFAULT_EMAIL_APP_DESC: &str = "Mailbox opens email links now.";
pub const USE_MAILBOX: &str = "Use Mailbox";
pub const DEFAULT_MAIL_INFO: &str = "Mailbox opens email links now.";
pub const GROUP_STARTUP: &str = "Startup";
pub const START_AT_LOGIN: &str = "Start Mailbox at login";
pub const START_AT_LOGIN_DESC: &str = "Mailbox runs in the background after you log in.";
pub const GROUP_BACKGROUND: &str = "Background";
pub const CLOSE_ACTION: &str = "When you close the window";
pub const CLOSE_ACTION_BACKGROUND: &str = "Keep running in the background";
pub const CLOSE_ACTION_QUIT: &str = "Quit Mailbox";
pub const CLOSE_ACTION_BACKGROUND_DESC: &str =
    "Mailbox gets new mail and shows notifications with no window open.";
pub const CLOSE_ACTION_QUIT_DESC: &str =
    "Mailbox quits and gets no new mail until you open it again.";
pub const GROUP_KEYBOARD: &str = "Keyboard";
pub const KEYBOARD_HINTS: &str = "Show keyboard hints";
pub const KEYBOARD_HINTS_DESC: &str =
    "Show key labels in tooltips, menus and the shortcut sheet.";
pub const GROUP_KEYS: &str = "Keys";
pub const SHORTCUT_SHEET: &str = "Shortcut sheet";
pub const SHORTCUT_SHEET_DESC: &str = "Every action and its key.";
pub const SHORTCUT_SHEET_KEY: &str = "?";
pub const RESET_ALL: &str = "Reset all";
pub const RESET_KEYS_INFO: &str = "Mailbox restored the built-in keys.";
pub const PRESET: &str = "Preset";
pub const PRESET_DESC: &str =
    "The set of built-in keys. Your own keys stay saved when you switch.";
pub const PRESET_MAILBOX: &str = "Mailbox";
pub const SEARCH_ACTIONS_KEYS: &str = "Search actions and keys";
pub const GROUP_APP: &str = "App";
pub const APP_SUBTITLE: &str = "In every page, unless a row says where.";
pub const KEY_BUILT_IN: &str = "Built-in";
pub const KEY_YOURS: &str = "Yours";
pub const KEY_QUIT: &str = "Quit";
pub const KEY_COMMAND_PALETTE: &str = "Command palette";
pub const KEY_GO_TO_MAIL: &str = "Go to mail";
pub const KEY_GO_TO_CALENDAR: &str = "Go to calendar";
pub const KEY_BACK: &str = "Back";
pub const KEY_FORWARD: &str = "Forward";
pub const KEY_FOCUS_NEXT: &str = "Move the focus to the next pane";
pub const KEY_FOCUS_NEXT_NOTE: &str = "Sidebar, list, reader, then a toast.";
pub const KEY_FOCUS_PREVIOUS: &str = "Move the focus to the previous pane";
pub const KEY_UNDO: &str = "Undo";
pub const KEY_UNDO_NOTE: &str = "Undo, then redo.";
pub const KEY_ARCHIVE: &str = "Archive";
pub const KEY_DELETE: &str = "Delete";
pub const KEY_STAR: &str = "Star";
pub const KEY_MARK_READ: &str = "Mark as read or unread";
pub const KEY_REPLY: &str = "Reply";
pub const KEY_REPLY_ALL: &str = "Reply all";
pub const KEY_COMPOSE: &str = "Compose";
pub const KEY_NO_MATCH_TITLE: &str = "No action matches";
pub const KEY_NO_MATCH_DESC: &str = "Clear the search or try a key.";
pub const GROUP_SENDER_PHOTOS: &str = "Sender photos";
pub const GRAVATAR_PHOTOS: &str = "Gravatar photos";
pub const GRAVATAR_PHOTOS_DESC: &str = "Mailbox sends a hash of each sender address to Gravatar.";
pub const COMPANY_LOGOS: &str = "Company logos";
pub const COMPANY_LOGOS_DESC: &str =
    "Mailbox sends sender domains to Google (t1.gstatic.com) for site icons.";
pub const SENDER_NO_PHOTO: &str = "Senders with no photo";
pub const SENDER_NO_PHOTO_INITIALS_DESC: &str = "Mailbox shows their initials.";
pub const SENDER_NO_PHOTO_DICEBEAR_DESC: &str =
    "DiceBear draws a picture from a hash of each sender address.";
pub const AVATAR_INITIALS: &str = "Initials";
pub const AVATAR_NOTIONISTS: &str = "Notionists";
pub const AVATAR_LORELEI: &str = "Lorelei";
pub const AVATAR_OPEN_PEEPS: &str = "Open Peeps";
pub const AVATAR_ADVENTURER: &str = "Adventurer";
pub const AVATAR_MICAH: &str = "Micah";
pub const AVATAR_THUMBS: &str = "Thumbs";
pub const AVATAR_BIG_SMILE: &str = "Big Smile";
pub const AVATAR_INITIALS_SAMPLE: [&str; 3] = ["LH", "OF", "KS"];

pub const GROUP_THEME: &str = "Interface";
pub const MODE: &str = "Mode";
pub const MODE_DESC: &str = "System follows your desktop.";
pub const HIDE_TITLE_BAR: &str = "Hide the title bar";
pub const HIDE_TITLE_BAR_DESC: &str =
    "The window buttons sit at the top right. Turn off to show the title bar of your desktop.";
pub const FONT: &str = "Font";
pub const FONT_DESC: &str = "Any font on this computer.";
pub const SEARCH_FONTS: &str = "Search fonts";
pub const NO_FONT_MATCH: &str = "No font matches that search.";
pub const ACCOUNT_STYLE: &str = "Account in the list";
pub const ACCOUNT_STYLE_DESC: &str =
    "How lists with more than one account show each thread's account.";
pub const ACCOUNT_STYLE_BAR: &str = "Bar";
pub const ACCOUNT_STYLE_DOT: &str = "Dot";
pub const ACCOUNT_STYLE_ICON: &str = "Icon";
pub const ACCOUNT_STYLE_AVATAR: &str = "Avatar";
pub const ACCOUNT_STYLE_BAR_DETAIL: &str = "A colored line at the left";
pub const ACCOUNT_STYLE_DOT_DETAIL: &str = "A colored dot by the time";
pub const ACCOUNT_STYLE_ICON_DETAIL: &str = "The account's icon by the time";
pub const ACCOUNT_STYLE_AVATAR_DETAIL: &str = "The account's avatar by the time";
pub const RELATIVE_TIMESTAMPS: &str = "Relative timestamps";
pub const RELATIVE_TIMESTAMPS_DESC: &str = "Hover shows the exact time.";
pub const DIM_READ_THREADS: &str = "Dim read threads";
pub const DIM_READ_THREADS_DESC: &str = "Read threads get lighter.";
pub const MATCH_HTML_MAIL: &str = "Match HTML mail to the theme";
pub const MATCH_HTML_MAIL_DESC: &str = "Formatted mail uses theme colors.";
pub const GROUP_COMPOSE: &str = "Compose";
pub const COMPOSE_PLAIN_TEXT: &str = "Compose in plain text";
pub const COMPOSE_PLAIN_TEXT_DESC: &str =
    "New messages have no formatting. Change it for one message in its More menu.";
pub const UNDO_SEND: &str = "Undo send";
pub const UNDO_SEND_DESC: &str = "How long sent mail waits, so you can take it back.";
pub const UNDO_SEND_OFF: &str = "Off";
pub const UNDO_SEND_5: &str = "5 seconds";
pub const UNDO_SEND_10: &str = "10 seconds";
pub const UNDO_SEND_20: &str = "20 seconds";
pub const UNDO_SEND_30: &str = "30 seconds";
pub const DEFAULT_REPLY: &str = "Default reply";
pub const DEFAULT_REPLY_DESC: &str = "What the reply key and the reply button do.";
pub const REPLY_DEFAULT_REPLY: &str = "Reply";
pub const REPLY_DEFAULT_REPLY_ALL: &str = "Reply all";
pub const MARK_EXTERNAL: &str = "Mark addresses outside my domains";
pub const MARK_EXTERNAL_DESC: &str =
    "Recipients at other domains show in the warning color, and Mailbox asks before it sends to them.";
pub const INTERNAL_DOMAINS: &str = "My domains";
pub const INTERNAL_DOMAINS_DESC: &str =
    "Separate them with commas. Empty: the domains of your accounts, without public mail services such as gmail.com.";
pub const DOMAINS_PLACEHOLDER: &str = "example.com";
pub const SAVE_DOMAINS: &str = "Save domains";
pub const GROUP_SNIPPETS: &str = "Snippets";
pub const SNIPPETS_SUBTITLE: &str =
    "Type ; or press Ctrl+; in a message to add one. Variables such as {first_name} take the values of the message.";
pub const NO_SNIPPETS_TITLE: &str = "No snippets yet";
pub const NO_SNIPPETS_DESC: &str = "Add a snippet to put text into a message with ; or Ctrl+;.";
pub const SNIPPET_NO_TEXT: &str = "No text";
pub const SNIPPET_NAME: &str = "Name";
pub const SNIPPET_NAME_DESC: &str = "Type ; and the name in a message to find it.";
pub const SNIPPET_SUBJECT: &str = "Subject";
pub const SNIPPET_SUBJECT_DESC: &str = "Optional. Used when the message has no subject.";
pub const SNIPPET_BODY: &str = "Text";
pub const SNIPPET_BODY_DESC: &str = "The text Mailbox adds to the message.";
pub const ADD_SNIPPET: &str = "Add a snippet";
pub const DELETE_SNIPPET: &str = "Delete snippet";
pub const SIDEBAR_COUNTS: &str = "Sidebar counts";
pub const SIDEBAR_COUNTS_NEW: &str = "New mail";
pub const SIDEBAR_COUNTS_UNREAD: &str = "All unread mail";
pub const SIDEBAR_COUNTS_NEW_DESC: &str =
    "Counts new mail from people since you last looked at your inbox.";
pub const SIDEBAR_COUNTS_UNREAD_DESC: &str =
    "Counts every unread thread in each inbox and folder.";
pub const MOTION: &str = "Motion";
pub const MOTION_DESC: &str = "Reduced stops movement.";
pub const MOTION_SYSTEM: &str = "System";
pub const MOTION_FULL: &str = "Full";
pub const MOTION_REDUCED: &str = "Reduced";
pub const SMOOTH_SCROLLING: &str = "Smooth scrolling";
pub const SMOOTH_SCROLLING_DESC: &str =
    "Each turn of the mouse wheel glides. Turn off to move at once.";
pub const LAYOUT: &str = "Layout";
pub const GROUP_LAYOUT: &str = "Layout";
pub const LAYOUT_DESC: &str = "Classic, Islands or Inverted changes the shape of the panes.";
pub const GROUP_STYLE: &str = "Style";
pub const STYLE_CLASSIC_DETAIL: &str = "Panes with thin lines";
pub const STYLE_ISLANDS_DETAIL: &str = "Panes set apart";
pub const STYLE_INVERTED_DETAIL: &str = "Lighter ground in dark";
pub const GROUP_TEXT: &str = "Text";
pub const TEXT_GROUP_SUBTITLE: &str =
    "For menus, lists and buttons. Mail keeps the fonts its sender chose.";
pub const TEXT_SIZE: &str = "Text size";
pub const TEXT_SIZE_DESC: &str = "Changes all text in Mailbox.";
pub const GROUP_MAIL_LIST: &str = "Mail list";
pub const DENSITY: &str = "Density";
pub const DENSITY_DESC: &str = "Comfortable adds a subject line.";
pub const READING_PANE_RIGHT: &str = "Right";
pub const READING_PANE_BOTTOM: &str = "Bottom";
pub const READING_PANE_RIGHT_DETAIL: &str = "The thread beside the list";
pub const READING_PANE_BOTTOM_DETAIL: &str = "The thread below the list";
pub const SYSTEM: &str = "System";
pub const DARK: &str = "Dark";
pub const LIGHT: &str = "Light";
pub const CLASSIC: &str = "Classic";
pub const ISLANDS: &str = "Islands";
pub const INVERTED: &str = "Inverted";
pub const COMPACT: &str = "Compact";
pub const COMFORTABLE: &str = "Comfortable";
pub const SMALLER: &str = "Smaller";
pub const DEFAULT: &str = "Default";
pub const LARGER: &str = "Larger";

pub const NO_ACCOUNTS_TITLE: &str = "No accounts yet";
pub const NO_ACCOUNTS_DESC: &str =
    "Add an account in the mail shell. Accounts and sync appear here.";
pub const GROUP_ACCOUNTS: &str = "Accounts";
pub const ACCOUNTS_NOTE: &str =
    "Account setup and sync live in the full shell. This screen shows the account list.";
pub const GROUP_YOUR_ACCOUNTS: &str = "Your accounts";
pub const ADD_ACCOUNT: &str = "Add account";
pub const SYNCED_JUST_NOW: &str = "Synced just now";
pub const GROUP_SYNC: &str = "Sync";
pub const SYNC_SUBTITLE: &str = "Older mail loads when you scroll to the end of a list.";
pub const SYNC_WINDOW: &str = "Sync window";
pub const SYNC_WINDOW_DESC: &str = "Applies to all accounts.";
pub const SYNC_WINDOW_14: &str = "14 days";
pub const SYNC_WINDOW_30: &str = "30 days";
pub const SYNC_WINDOW_90: &str = "90 days";
pub const SYNC_WINDOW_YEAR: &str = "1 year";
pub const SYNC_WINDOW_ALL: &str = "all mail";

pub const GROUP_BACKUP: &str = "Backup";
pub const GROUP_ACTIONS: &str = "Actions";
pub const ROW_BACKUP: &str = "Profile backup";
pub const READY: &str = "Ready";
pub const UNAVAILABLE: &str = "Unavailable";
pub const IMPORT_EXPORT_READY: &str = "Settings are ready to export and import.";
pub const IMPORT_EXPORT_UNAVAILABLE: &str =
    "Settings export and import need a writable profile. Start Mailbox without --demo.";
pub const EXPORT: &str = "Export settings";
pub const IMPORT: &str = "Import settings";
pub const EXPORT_INFO: &str = "Settings export is ready. The desktop shell opens the save dialog.";
pub const IMPORT_INFO: &str = "Settings import is ready. The desktop shell opens the file picker.";
pub const EXPORT_UNAVAILABLE: &str =
    "Mailbox cannot export settings without a writable profile.";
pub const IMPORT_UNAVAILABLE: &str = "Mailbox cannot import settings without a writable profile.";

pub const GROUP_MAIL: &str = "Mail";
pub const GROUP_SYSTEM: &str = "System";
pub const SYSTEM_NOTIFICATIONS: &str = "Notifications";
pub const SYSTEM_NOTIFICATIONS_DESC: &str =
    "Turned off in System Settings. New mail shows no banner.";
pub const SCOPE: &str = "Notify about";
pub const SCOPE_DESC: &str = "Choose which new mail shows a notification.";
pub const SCOPE_DESC_ALL: &str = "Every new message in your inboxes.";
pub const SCOPE_DESC_PEOPLE: &str =
    "Mail from people skips receipts, alerts and mailing lists.";
pub const SCOPE_DESC_NOTHING: &str = "Problems that stop your mail still notify you.";
pub const SCOPE_ALL: &str = "All new mail";
pub const SCOPE_PEOPLE: &str = "Mail from people";
pub const SCOPE_NOTHING: &str = "Nothing";
pub const GROUP_BY_ACCOUNT: &str = "By account";
pub const BY_ACCOUNT_SUBTITLE: &str = "Set a different choice for one account.";
pub const ACCOUNT_SCOPE_DEFAULT: &str = "Default · Mail from people";
pub const ACCOUNT_SCOPE_SAME: &str = "Default";
pub const NOTIFY_PEOPLE: &str = "New mail from people";
pub const NOTIFY_PEOPLE_DESC: &str = "Show notifications for messages from people you know.";

pub const GROUP_REMOTE_CONTENT: &str = "Remote content";
pub const REMOTE_IMAGES: &str = "Load remote images";
pub const REMOTE_IMAGES_ON_DESC: &str =
    "Senders can see when Mailbox loads their images.";
pub const REMOTE_IMAGES_OFF_DESC: &str =
    "Mailbox blocks them. A message offers \"Show images\".";

pub const GROUP_BOOKING: &str = "Booking";
pub const BOOKING_NOTIFY: &str = "Desktop notifications";
pub const BOOKING_NOTIFY_DESC: &str =
    "Mailbox tells you when someone books, cancels or moves a booking.";
pub const BOOKING_NOTIFY_EMAIL: &str = "Email notifications";
pub const BOOKING_NOTIFY_EMAIL_DESC: &str =
    "The booking service sends the same news to your booking email address.";
pub const BOOKING_NOTIFY_EMAIL_NOTE: &str =
    "Applies when Booking is set up on this computer.";

pub const GROUP_AGENT_ACCESS: &str = "Agent access";
pub const AGENT_ACCESS: &str = "Access level";
pub const AGENT_ACCESS_DESC: &str =
    "Choose how much connected agents can do with your mail and calendar.";
pub const AGENT_OFF: &str = "Off";
pub const AGENT_OFF_DESC: &str = "No agent can connect.";
pub const AGENT_READ_ONLY: &str = "Read only";
pub const AGENT_READ_ONLY_DESC: &str =
    "Agents can read mail and calendar data. They cannot change it.";
pub const AGENT_READ_WRITE: &str = "Read and write";
pub const AGENT_READ_WRITE_DESC: &str = "Agents can read and change mail and calendar data.";
pub const ROW_CURRENT_ACCESS: &str = "Current access";
pub const GROUP_BACKEND: &str = "Backend";
pub const ROW_AI_BACKEND: &str = "AI backend";
pub const AI_BACKEND_NONE: &str = "No AI backend connected";
pub const AI_BACKEND_CONNECTED: &str = "Connected";
pub const AI_BACKEND_NOT_CONNECTED: &str = "Not connected";

pub const GROUP_MESSAGES: &str = "Messages";
pub const PREPARED_PAGES: &str = "Prepare messages";
pub const PREPARED_PAGES_DESC: &str =
    "Mailbox prepares the messages you are likely to open next, so they open at once. Each prepared message uses about 40 MB of memory.";
pub const PREPARED_OFF: &str = "Off";
pub const PREPARED_2: &str = "2 messages";
pub const PREPARED_4: &str = "4 messages";
pub const GROUP_SEARCH: &str = "Search";
pub const SEARCH_SERVER: &str = "Search on server";
pub const SEARCH_SERVER_DESC: &str =
    "Mailbox sends search requests to your mail server. When this is off, messages that Mailbox has not downloaded do not appear in search results.";
pub const GROUP_TEXT_EDITOR: &str = "Text editor";
pub const OWN_EDITOR: &str = "Write in my own editor";
pub const OWN_EDITOR_DESC: &str =
    "Write the text of a message in your own editor, such as Vim, Emacs or gedit. Each save fills in the message here. You always send it yourself.";
pub const EDITOR_COMMAND: &str = "Editor";
pub const EDITOR_COMMAND_DESC: &str =
    "The command that opens a file, as git's editor setting. Mailbox adds the file at the end, and opens editors such as Vim and Nano in your terminal.";
pub const EDITOR_COMMAND_QUOTES: &str = "Mailbox could not read this command. Check its quotes.";
pub const EDITOR_COMMAND_EMPTY: &str = "Type the command of your editor, such as nvim or gedit.";
pub const EDITOR_EVERY_MESSAGE: &str = "Write every message in editor";
pub const EDITOR_EVERY_MESSAGE_DESC: &str =
    "New messages and replies open in your editor first. Ctrl Shift E opens one message in it.";

pub const GROUP_VERSION: &str = "This version";
pub const ROW_VERSION: &str = "Version";
pub const ROW_APP_ID: &str = "App ID";
pub const ROW_PROFILE: &str = "Profile";
pub const ROW_LICENSE: &str = "License";
pub const LICENSE_TEXT: &str = "GNU General Public License, version 3 or later";

pub const STATUS_SAVED: &str = "Settings saved";
pub const STATUS_SESSION: &str = "Saved for this session";
pub const STATUS_SAVING: &str = "Saving settings";
pub const STATUS_SAVE_ERROR: &str =
    "Mailbox could not save this setting. Check that the profile can be written, then try again.";
pub const REJECT_PREPARED: &str = "Choose 0, 2 or 4 prepared messages.";
pub const REJECT_FONT: &str = "Choose a font name.";
pub const REJECT_SNIPPET_NAME: &str = "Add a name to find this snippet.";
pub const REJECT_SNIPPET_MISSING: &str = "Mailbox could not find that snippet.";
pub const REJECT_ACCOUNT_SCOPE: &str = "Choose an account to set its notification scope.";
pub const REJECT_UNSUPPORTED: &str = "That action does not change a setting.";
