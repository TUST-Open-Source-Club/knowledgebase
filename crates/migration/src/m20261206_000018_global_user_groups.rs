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
                    .table(UserGroups::Table)
                    .if_not_exists()
                    .col(
                        ColumnDef::new(UserGroups::Id)
                            .big_integer()
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(UserGroups::Name).string_len(64).not_null())
                    .col(
                        ColumnDef::new(UserGroups::Description)
                            .string_len(255)
                            .not_null()
                            .default(""),
                    )
                    .col(
                        ColumnDef::new(UserGroups::CreatedBy)
                            .big_integer()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(UserGroups::CreatedAt)
                            .timestamp_with_time_zone()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .col(
                        ColumnDef::new(UserGroups::UpdatedAt)
                            .timestamp_with_time_zone()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("fk_user_groups_created_by")
                            .from(UserGroups::Table, UserGroups::CreatedBy)
                            .to(Users::Table, Users::Id),
                    )
                    .to_owned(),
            )
            .await?;
        manager
            .create_index(
                Index::create()
                    .name("idx_user_groups_name")
                    .table(UserGroups::Table)
                    .col(UserGroups::Name)
                    .unique()
                    .to_owned(),
            )
            .await?;
        manager
            .create_table(
                Table::create()
                    .table(UserGroupMembers::Table)
                    .if_not_exists()
                    .col(
                        ColumnDef::new(UserGroupMembers::GroupId)
                            .big_integer()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(UserGroupMembers::UserId)
                            .big_integer()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(UserGroupMembers::JoinedAt)
                            .timestamp_with_time_zone()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .primary_key(
                        Index::create()
                            .name("pk_user_group_members")
                            .col(UserGroupMembers::GroupId)
                            .col(UserGroupMembers::UserId),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("fk_user_group_members_group")
                            .from(UserGroupMembers::Table, UserGroupMembers::GroupId)
                            .to(UserGroups::Table, UserGroups::Id)
                            .on_delete(ForeignKeyAction::Cascade),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("fk_user_group_members_user")
                            .from(UserGroupMembers::Table, UserGroupMembers::UserId)
                            .to(Users::Table, Users::Id)
                            .on_delete(ForeignKeyAction::Cascade),
                    )
                    .to_owned(),
            )
            .await?;
        manager
            .create_table(
                Table::create()
                    .table(SpaceGroupGrants::Table)
                    .if_not_exists()
                    .col(
                        ColumnDef::new(SpaceGroupGrants::SpaceId)
                            .big_integer()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(SpaceGroupGrants::GroupId)
                            .big_integer()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(SpaceGroupGrants::Permission)
                            .string_len(16)
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(SpaceGroupGrants::CreatedBy)
                            .big_integer()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(SpaceGroupGrants::CreatedAt)
                            .timestamp_with_time_zone()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .primary_key(
                        Index::create()
                            .name("pk_space_group_grants")
                            .col(SpaceGroupGrants::SpaceId)
                            .col(SpaceGroupGrants::GroupId),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("fk_space_group_grants_space")
                            .from(SpaceGroupGrants::Table, SpaceGroupGrants::SpaceId)
                            .to(Spaces::Table, Spaces::Id)
                            .on_delete(ForeignKeyAction::Cascade),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("fk_space_group_grants_group")
                            .from(SpaceGroupGrants::Table, SpaceGroupGrants::GroupId)
                            .to(UserGroups::Table, UserGroups::Id)
                            .on_delete(ForeignKeyAction::Cascade),
                    )
                    .to_owned(),
            )
            .await?;

        // 删除旧的空间内分组。
        manager
            .drop_table(Table::drop().table(OldSpaceGroupMembers::Table).to_owned())
            .await?;
        manager
            .drop_table(Table::drop().table(OldSpaceGroups::Table).to_owned())
            .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(SpaceGroupGrants::Table).to_owned())
            .await?;
        manager
            .drop_table(Table::drop().table(UserGroupMembers::Table).to_owned())
            .await?;
        manager
            .drop_table(Table::drop().table(UserGroups::Table).to_owned())
            .await
    }
}

#[derive(DeriveIden)]
enum UserGroups {
    Table,
    Id,
    Name,
    Description,
    CreatedBy,
    CreatedAt,
    UpdatedAt,
}

#[derive(DeriveIden)]
enum UserGroupMembers {
    Table,
    GroupId,
    UserId,
    JoinedAt,
}

#[derive(DeriveIden)]
enum SpaceGroupGrants {
    Table,
    SpaceId,
    GroupId,
    Permission,
    CreatedBy,
    CreatedAt,
}

#[derive(DeriveIden)]
enum OldSpaceGroups {
    #[sea_orm(iden = "space_groups")]
    Table,
}

#[derive(DeriveIden)]
enum OldSpaceGroupMembers {
    #[sea_orm(iden = "space_group_members")]
    Table,
}
