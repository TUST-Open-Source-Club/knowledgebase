pub use sea_orm_migration::prelude::*;

mod m20261008_000001_create_users;
mod m20261008_000002_create_refresh_tokens;
mod m20261008_000003_create_login_challenges;
mod m20261008_000004_create_spaces;
mod m20261008_000005_create_space_members;
mod m20261008_000006_create_documents;
mod m20261008_000007_create_document_versions;
mod m20261206_000008_create_comments;
mod m20261206_000009_create_media;
mod m20261206_000010_add_document_sort_order;
mod m20261206_000011_create_share_links;
mod m20261206_000012_create_audit_logs;
mod m20261206_000013_create_site_settings;
mod m20261206_000014_add_user_site_admin;
mod m20261206_000015_add_site_registration_flag;
mod m20261206_000016_add_space_public;
mod m20261206_000017_create_space_groups;
mod m20261206_000018_global_user_groups;

pub struct Migrator;

#[async_trait::async_trait]
impl MigratorTrait for Migrator {
    fn migrations() -> Vec<Box<dyn MigrationTrait>> {
        vec![
            Box::new(m20261008_000001_create_users::Migration),
            Box::new(m20261008_000002_create_refresh_tokens::Migration),
            Box::new(m20261008_000003_create_login_challenges::Migration),
            Box::new(m20261008_000004_create_spaces::Migration),
            Box::new(m20261008_000005_create_space_members::Migration),
            Box::new(m20261008_000006_create_documents::Migration),
            Box::new(m20261008_000007_create_document_versions::Migration),
            Box::new(m20261206_000008_create_comments::Migration),
            Box::new(m20261206_000009_create_media::Migration),
            Box::new(m20261206_000010_add_document_sort_order::Migration),
            Box::new(m20261206_000011_create_share_links::Migration),
            Box::new(m20261206_000012_create_audit_logs::Migration),
            Box::new(m20261206_000013_create_site_settings::Migration),
            Box::new(m20261206_000014_add_user_site_admin::Migration),
            Box::new(m20261206_000015_add_site_registration_flag::Migration),
            Box::new(m20261206_000016_add_space_public::Migration),
            Box::new(m20261206_000017_create_space_groups::Migration),
            Box::new(m20261206_000018_global_user_groups::Migration),
        ]
    }
}
