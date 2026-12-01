//! Helpers for a component's properties as a whole: read them as a map, fill them from one,
//! and put them back to their defaults. PHP: `all()`, `only()`, `except()`, `fill()`,
//! `reset()`, `pull()`.

use laravel::{Result, abort_with};
use serde::Serialize;
use serde_json::{Map, Value};

use crate::component::{AnyComponent, Component, from_state, set_path};

/// Every property of the component.
pub fn all<C: Component>(component: &C) -> Result<Map<String, Value>> {
    AnyComponent::state(component)
}

/// The named properties of the component.
pub fn only<C: Component>(component: &C, properties: &[&str]) -> Result<Map<String, Value>> {
    Ok(all(component)?.into_iter().filter(|(name, _)| properties.contains(&name.as_str())).collect())
}

/// Every property of the component but the named ones.
pub fn except<C: Component>(component: &C, properties: &[&str]) -> Result<Map<String, Value>> {
    Ok(all(component)?.into_iter().filter(|(name, _)| !properties.contains(&name.as_str())).collect())
}

/// Sets the component's properties from a map or any value that serialises to one. Keys may be
/// dotted paths. Keys that are not properties of the component are ignored.
pub fn fill<C: Component>(component: &mut C, values: &impl Serialize) -> Result<()> {
    let values = serde_json::to_value(values)
        .map_err(|error| abort_with(500, format!("The values to fill with can't be serialised: {error}")))?;
    let Value::Object(values) = values else {
        return Err(abort_with(500, "A component is filled from a map of property names and values."));
    };

    let mut state = all(component)?;
    for (path, value) in values {
        // `set_path` refuses paths whose first segment is not a property.
        let _ = set_path(&mut state, &path, value);
    }
    *component = from_state(state)?;

    Ok(())
}

/// Puts the named properties back to the values a new component has. A dotted path resets one
/// nested value; if a new component has nothing there, the key is removed.
pub fn reset<C: Component + Default>(component: &mut C, paths: &[&str]) -> Result<()> {
    let defaults = all(&C::default())?;
    let mut state = all(component)?;
    for path in paths {
        match value_at(&defaults, path) {
            Some(default) => set_path(&mut state, path, default)?,
            None => remove_path(&mut state, path),
        }
    }
    *component = from_state(state)?;

    Ok(())
}

/// Puts every property back to the value a new component has.
pub fn reset_all<C: Component + Default>(component: &mut C) -> Result<()> {
    reset_except(component, &[])
}

/// Puts every property but the named ones back to the value a new component has.
pub fn reset_except<C: Component + Default>(component: &mut C, keep: &[&str]) -> Result<()> {
    let mut state = all(&C::default())?;
    for (name, value) in all(component)? {
        if keep.contains(&name.as_str()) {
            state.insert(name, value);
        }
    }
    *component = from_state(state)?;

    Ok(())
}

/// Returns the value at a property path and resets it.
pub fn pull<C: Component + Default>(component: &mut C, path: &str) -> Result<Value> {
    let value = value_at(&all(component)?, path).unwrap_or(Value::Null);
    reset(component, &[path])?;

    Ok(value)
}

/// Returns the named properties, or all of them when given none, and resets them.
pub fn pull_all<C: Component + Default>(component: &mut C, properties: &[&str]) -> Result<Map<String, Value>> {
    if properties.is_empty() {
        let values = all(component)?;
        reset_all(component)?;
        return Ok(values);
    }

    let values = only(component, properties)?;
    reset(component, properties)?;

    Ok(values)
}

fn value_at(state: &Map<String, Value>, path: &str) -> Option<Value> {
    let mut segments = path.split('.');
    let mut value = state.get(segments.next()?)?;
    for segment in segments {
        value = match value {
            Value::Array(items) => items.get(segment.parse::<usize>().ok()?)?,
            other => other.get(segment)?,
        };
    }

    Some(value.clone())
}

/// Removes the value at a dotted path: a list loses the element and closes the gap, a map
/// loses the key. A path that leads nowhere is left alone.
pub(crate) fn remove_path(state: &mut Map<String, Value>, path: &str) {
    let Some((parent, last)) = path.rsplit_once('.') else {
        return;
    };
    let mut segments = parent.split('.');
    let Some(mut target) = segments.next().and_then(|first| state.get_mut(first)) else { return };
    for segment in segments {
        let next = match target {
            Value::Array(items) => segment.parse::<usize>().ok().and_then(|index| items.get_mut(index)),
            other => other.get_mut(segment),
        };
        let Some(next) = next else { return };
        target = next;
    }

    match target {
        Value::Array(items) => {
            if let Ok(index) = last.parse::<usize>()
                && index < items.len()
            {
                items.remove(index);
            }
        }
        Value::Object(fields) => {
            fields.remove(last);
        }
        _ => {}
    }
}
