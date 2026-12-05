use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_table(
                Table::create()
                    .table(SiteSettings::Table)
                    .if_not_exists()
                    .col(
                        ColumnDef::new(SiteSettings::Id)
                            .integer()
                            .not_null()
                            .primary_key(),
                    )
                    .col(
                        ColumnDef::new(SiteSettings::SiteName)
                            .string_len(128)
                            .not_null()
                            .default("天穹 KnowledgeBase"),
                    )
                    .col(
                        ColumnDef::new(SiteSettings::SiteShortName)
                            .string_len(64)
                            .not_null()
                            .default("天穹"),
                    )
                    .col(
                        ColumnDef::new(SiteSettings::SiteSubtitle)
                            .string_len(128)
                            .not_null()
                            .default("开源协会知识库"),
                    )
                    .col(
                        ColumnDef::new(SiteSettings::SiteDescription)
                            .string_len(512)
                            .not_null()
                            .default("天津科技大学开放原子开源协会的类语雀知识库：空间、文档、版本、评论、搜索与实时协作。"),
                    )
                    .col(
                        ColumnDef::new(SiteSettings::LogoUrl)
                            .string_len(512)
                            .not_null()
                            .default("/icon/favicon.svg"),
                    )
                    .col(
                        ColumnDef::new(SiteSettings::CreatorName)
                            .string_len(255)
                            .not_null()
                            .default("天津科技大学开放原子开源协会"),
                    )
                    .col(
                        ColumnDef::new(SiteSettings::CreatorUrl)
                            .string_len(512)
                            .not_null()
                            .default("https://github.com/TUST-Open-Source-Club"),
                    )
                    .col(
                        ColumnDef::new(SiteSettings::FooterText)
                            .string_len(255)
                            .not_null()
                            .default("知识在连接中持续生长"),
                    )
                    .col(
                        ColumnDef::new(SiteSettings::ContactEmail)
                            .string_len(255)
                            .not_null()
                            .default(""),
                    )
                    .col(
                        ColumnDef::new(SiteSettings::UpdatedAt)
                            .timestamp_with_time_zone()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .to_owned(),
            )
            .await?;

        // 单例配置：迁移时写入默认行，后续只做 UPDATE。
        manager
            .get_connection()
            .execute_unprepared("INSERT INTO site_settings (id) VALUES (1)")
            .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(SiteSettings::Table).to_owned())
            .await
    }
}

#[derive(DeriveIden)]
pub enum SiteSettings {
    Table,
    Id,
    SiteName,
    SiteShortName,
    SiteSubtitle,
    SiteDescription,
    LogoUrl,
    CreatorName,
    CreatorUrl,
    FooterText,
    ContactEmail,
    UpdatedAt,
    AllowRegistration,
}
