use sea_orm_migration::prelude::*;

use crate::m20261008_000001_create_users::Users;
use crate::m20261008_000004_create_spaces::Spaces;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_table(
                Table::create()
                    .table(SpaceGroups::Table)
                    .if_not_exists()
                    .col(
                        ColumnDef::new(SpaceGroups::Id)
                            .big_integer()
                            .not_null()
                            .primary_key(),
                    )
                    .col(
                        ColumnDef::new(SpaceGroups::SpaceId)
                            .big_integer()
                            .not_null(),
                    )
                    .col(ColumnDef::new(SpaceGroups::Name).string_len(64).not_null())
                    .col(
                        ColumnDef::new(SpaceGroups::Permission)
                            .string_len(16)
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(SpaceGroups::CreatedBy)
                            .big_integer()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(SpaceGroups::CreatedAt)
                            .timestamp_with_time_zone()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .col(
                        ColumnDef::new(SpaceGroups::UpdatedAt)
                            .timestamp_with_time_zone()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("fk_space_groups_space_id")
                            .from(SpaceGroups::Table, SpaceGroups::SpaceId)
                            .to(Spaces::Table, Spaces::Id)
                            .on_delete(ForeignKeyAction::Cascade),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("fk_space_groups_created_by")
                            .from(SpaceGroups::Table, SpaceGroups::CreatedBy)
                            .to(Users::Table, Users::Id),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_space_groups_space_name")
                    .table(SpaceGroups::Table)
                    .col(SpaceGroups::SpaceId)
                    .col(SpaceGroups::Name)
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_table(
                Table::create()
                    .table(SpaceGroupMembers::Table)
                    .if_not_exists()
                    .col(
                        ColumnDef::new(SpaceGroupMembers::GroupId)
                            .big_integer()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(SpaceGroupMembers::UserId)
                            .big_integer()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(SpaceGroupMembers::JoinedAt)
                            .timestamp_with_time_zone()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .primary_key(
                        Index::create()
                            .name("pk_space_group_members")
                            .col(SpaceGroupMembers::GroupId)
                            .col(SpaceGroupMembers::UserId),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("fk_space_group_members_group_id")
                            .from(SpaceGroupMembers::Table, SpaceGroupMembers::GroupId)
                            .to(SpaceGroups::Table, SpaceGroups::Id)
                            .on_delete(ForeignKeyAction::Cascade),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("fk_space_group_members_user_id")
                            .from(SpaceGroupMembers::Table, SpaceGroupMembers::UserId)
                            .to(Users::Table, Users::Id)
                            .on_delete(ForeignKeyAction::Cascade),
                    )
                    .to_owned(),
            )
            .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(SpaceGroupMembers::Table).to_owned())
            .await?;
        manager
            .drop_table(Table::drop().table(SpaceGroups::Table).to_owned())
            .await
    }
}

#[derive(DeriveIden)]
enum SpaceGroups {
    Table,
    Id,
    SpaceId,
    Name,
    Permission,
    CreatedBy,
    CreatedAt,
    UpdatedAt,
}

#[derive(DeriveIden)]
enum SpaceGroupMembers {
    Table,
    GroupId,
    UserId,
    JoinedAt,
}
