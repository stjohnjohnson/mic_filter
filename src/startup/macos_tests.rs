//! An Objective-C test service exercises the production selector/BOOL/NSError
//! bridge without registering or unregistering any real login item.
use std::cell::Cell;

use objc2::{ClassType, DeclaredClass, declare_class, mutability, runtime::NSObject};
use objc2_foundation::NSString;

use super::*;

struct Ivars {
    status: Cell<isize>,
    after: isize,
    fail: bool,
    registers: Cell<usize>,
    unregisters: Cell<usize>,
}

declare_class!(
    struct TestLoginService;

    // SAFETY: NSObject has no subclass requirements; all mutable ivars use Cell.
    unsafe impl ClassType for TestLoginService {
        type Super = NSObject;
        type Mutability = mutability::InteriorMutable;
        const NAME: &'static str = "MicProcessorStartupTestLoginService";
    }

    impl DeclaredClass for TestLoginService {
        type Ivars = Ivars;
    }

    unsafe impl TestLoginService {
        #[method(status)]
        fn raw_status(&self) -> isize {
            self.ivars().status.get()
        }

        #[method(registerAndReturnError:)]
        fn register(&self, error: *mut *mut NSError) -> bool {
            self.ivars().registers.set(self.ivars().registers.get() + 1);
            self.complete(error)
        }

        #[method(unregisterAndReturnError:)]
        fn unregister(&self, error: *mut *mut NSError) -> bool {
            self.ivars().unregisters.set(self.ivars().unregisters.get() + 1);
            self.complete(error)
        }
    }
);

impl TestLoginService {
    fn new(before: isize, after: isize, fail: bool) -> Retained<Self> {
        let this = Self::alloc().set_ivars(Ivars {
            status: Cell::new(before),
            after,
            fail,
            registers: Cell::new(0),
            unregisters: Cell::new(0),
        });
        // SAFETY: ivars are initialized before NSObject's designated initializer.
        unsafe { msg_send_id![super(this), init] }
    }

    fn complete(&self, error: *mut *mut NSError) -> bool {
        self.ivars().status.set(self.ivars().after);
        if self.ivars().fail && !error.is_null() {
            // SAFETY: the production msg_send bridge supplies a valid NSError**.
            // Return an autoreleased error, matching Cocoa's ownership contract.
            unsafe {
                *error = Retained::autorelease_ptr(NSError::errorWithDomain_code_userInfo(
                    &NSString::from_str("MicProcessorStartupTest"),
                    42,
                    None,
                ));
            }
        }
        !self.ivars().fail
    }
}

#[test]
fn native_status_bridge_maps_every_known_state_and_rejects_unknown_values() {
    for (raw, expected) in [
        (0, Status::Disabled),
        (1, Status::Enabled),
        (2, Status::RequiresApproval),
        (3, Status::NotFound),
    ] {
        assert_eq!(
            service_status(&TestLoginService::new(raw, raw, false)).unwrap(),
            expected
        );
    }
    assert!(service_status(&TestLoginService::new(99, 99, false)).is_err());
}

#[test]
fn native_enable_disable_and_missing_registration_use_the_correct_selectors() {
    for before in [0, 3] {
        let service = TestLoginService::new(before, 1, false);
        assert_eq!(
            set_service_enabled(&service, true).unwrap(),
            Status::Enabled
        );
        assert_eq!(
            (
                service.ivars().registers.get(),
                service.ivars().unregisters.get()
            ),
            (1, 0)
        );
    }
    for before in [1, 2] {
        let service = TestLoginService::new(before, 0, false);
        assert_eq!(
            set_service_enabled(&service, false).unwrap(),
            Status::Disabled
        );
        assert_eq!(
            (
                service.ivars().registers.get(),
                service.ivars().unregisters.get()
            ),
            (0, 1)
        );
    }
}

#[test]
fn repeated_native_requests_do_not_mutate_registration() {
    for (before, enabled) in [(0, false), (3, false), (1, true), (2, true)] {
        let service = TestLoginService::new(before, 99, true);
        assert_eq!(
            set_service_enabled(&service, enabled).unwrap(),
            service_status(&service).unwrap()
        );
        assert_eq!(
            (
                service.ivars().registers.get(),
                service.ivars().unregisters.get()
            ),
            (0, 0)
        );
    }
}

#[test]
fn native_errors_propagate_on_both_mutation_paths() {
    objc2::rc::autoreleasepool(|_| {
        for (before, after, enabled) in [(0, 0, true), (1, 1, false)] {
            let service = TestLoginService::new(before, after, true);
            let error = set_service_enabled(&service, enabled)
                .unwrap_err()
                .to_string();
            assert!(error.contains("MicProcessorStartupTest"), "{error}");
            assert_eq!(service_status(&service).unwrap().is_registered(), !enabled);
        }
    });
}

#[test]
fn native_registration_denial_with_pending_approval_is_reported_as_pending() {
    objc2::rc::autoreleasepool(|_| {
        let service = TestLoginService::new(0, 2, true);
        assert_eq!(
            set_service_enabled(&service, true).unwrap(),
            Status::RequiresApproval
        );
    });
}

#[test]
fn native_success_without_the_requested_state_is_an_error() {
    for (before, after, enabled) in [(0, 0, true), (1, 1, false)] {
        let service = TestLoginService::new(before, after, false);
        assert!(
            set_service_enabled(&service, enabled)
                .unwrap_err()
                .to_string()
                .contains("not applied")
        );
    }
}
