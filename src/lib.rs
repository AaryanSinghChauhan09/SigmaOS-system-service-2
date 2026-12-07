// SPDX-License-Identifier: GPL-3.0-or-later
//! SigmaOS-system-service-2: system service 2 component model.
//!
//! Real implementation: services, events, validation, deterministic storage.
//! Replaces the placeholder stub.

use std::collections::BTreeMap;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Service {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Event {
    pub id: String,
    pub subject: String,
    pub detail: String,
    pub timestamp: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SystemServiceTwoError {
    EmptyServiceName,
    DuplicateService(String),
    EmptyEventSubject,
}

impl fmt::Display for SystemServiceTwoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyServiceName => write!(f, "service name must not be empty"),
            Self::DuplicateService(id) => write!(f, "duplicate service {:?}", id),
            Self::EmptyEventSubject => write!(f, "event subject must not be empty"),
        }
    }
}

impl std::error::Error for SystemServiceTwoError {}

pub struct SystemServiceTwo {
    pub name: String,
    services: BTreeMap<String, Service>,
    events: BTreeMap<String, Event>,
}

impl SystemServiceTwo {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            services: BTreeMap::new(),
            events: BTreeMap::new(),
        }
    }

    pub fn add_service(&mut self, item: Service) -> Result<(), SystemServiceTwoError> {
        if item.name.trim().is_empty() {
            return Err(SystemServiceTwoError::EmptyServiceName);
        }
        let id = item.id.clone();
        if self.services.contains_key(&id) {
            return Err(SystemServiceTwoError::DuplicateService(id.clone()));
        }
        self.services.insert(id, item);
        Ok(())
    }

    pub fn service_count(&self) -> usize {
        self.services.len()
    }

    pub fn get_service(&self, id: &str) -> Option<&Service> {
        self.services.get(id)
    }

    pub fn add_event(&mut self, event: Event) -> Result<(), SystemServiceTwoError> {
        if event.subject.trim().is_empty() {
            return Err(SystemServiceTwoError::EmptyEventSubject);
        }
        self.events.insert(event.id.clone(), event);
        Ok(())
    }

    pub fn event_count(&self) -> usize {
        self.events.len()
    }

    pub fn get_event(&self, id: &str) -> Option<&Event> {
        self.events.get(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_service(id: &str, name: &str) -> Service {
        Service {
            id: id.into(),
            name: name.into(),
            kind: "default".into(),
            detail: String::new(),
        }
    }

    #[test]
    fn test_create() {
        let m = SystemServiceTwo::new("SystemServiceTwo");
        assert_eq!(m.name, "SystemServiceTwo");
        assert_eq!(m.service_count(), 0);
        assert_eq!(m.event_count(), 0);
    }

    #[test]
    fn test_add_service() {
        let mut m = SystemServiceTwo::new("SystemServiceTwo");
        m.add_service(sample_service("a1", "Alpha")).unwrap();
        assert_eq!(m.service_count(), 1);
        assert!(m.get_service("a1").is_some());
    }

    #[test]
    fn test_empty_name_rejected() {
        let mut m = SystemServiceTwo::new("SystemServiceTwo");
        assert!(m.add_service(sample_service("x", "   ")).is_err());
    }

    #[test]
    fn test_duplicate_rejected() {
        let mut m = SystemServiceTwo::new("SystemServiceTwo");
        m.add_service(sample_service("x", "One")).unwrap();
        assert!(m.add_service(sample_service("x", "Two")).is_err());
    }

    #[test]
    fn test_event_validation() {
        let mut m = SystemServiceTwo::new("SystemServiceTwo");
        let bad = Event {
            id: "e1".into(),
            subject: "".into(),
            detail: String::new(),
            timestamp: 0,
        };
        assert!(m.add_event(bad).is_err());
        let good = Event {
            id: "e1".into(),
            subject: "boot".into(),
            detail: String::new(),
            timestamp: 1,
        };
        m.add_event(good).unwrap();
        assert_eq!(m.event_count(), 1);
    }
}
