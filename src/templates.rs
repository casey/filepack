use super::*;

pub use self::{directory::DirectoryHtml, package::PackageHtml};

pub(crate) use self::{
  account::AccountHtml, copyright::CopyrightHtml, directory_table::DirectoryTableHtml,
  error::ErrorHtml, files::FilesHtml, footer::FooterHtml, history::HistoryHtml, home::HomeHtml,
  info::InfoHtml, item::ItemHtml, key::KeyHtml, login::LoginHtml, media::MediaHtml,
  package_table::PackageTableHtml, package_text::PackageTextHtml, packages::PackagesHtml,
  page::PageHtml, profile::ProfileHtml, register::RegisterHtml,
};

mod account;
mod copyright;
mod directory;
mod directory_table;
mod error;
mod files;
mod footer;
mod history;
mod home;
mod info;
mod item;
mod key;
mod login;
mod media;
mod package;
mod package_table;
mod package_text;
mod packages;
mod page;
mod profile;
mod register;
