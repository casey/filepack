use super::*;

pub(crate) enum RedirectConfig {
  Disabled,
  Enabled {
    destination: RedirectDestination,
    domains: HashSet<Domain>,
  },
}
