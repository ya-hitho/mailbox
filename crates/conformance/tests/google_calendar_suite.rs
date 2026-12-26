//! The calendar conformance suite on the Google Calendar adapter and [`FakeGoogle`].
use mailbox_conformance::google_calendar::FakeGoogle;

mailbox_conformance::calendar_suite!(FakeGoogle::start);
