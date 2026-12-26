use sqlx::{PgConnection, PgPool, Postgres, Row, Transaction};

use crate::domain::family::{
    FamilyRow, NewFamily, NewPerson, PersonRow, UpdateFamilyFields, UpdatePersonFields,
};
use crate::error::AppError;

#[derive(Clone)]
pub struct FamilyRepo {
    pool: PgPool,
}

impl FamilyRepo {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    pub async fn begin_tx(&self) -> Result<Transaction<'_, Postgres>, AppError> {
        Ok(self.pool.begin().await?)
    }

    pub async fn insert_family(
        &self,
        tx: &mut Transaction<'_, Postgres>,
        family: &NewFamily,
    ) -> Result<FamilyRow, AppError> {
        let row = sqlx::query(
            r#"
            INSERT INTO family (
                kk, address, rt, rw, kb, status_hamil, disability, putus_sekolah, updated_at
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, NOW())
            RETURNING id, kk, address, rt, rw, kb, status_hamil, disability, putus_sekolah, updated_at
            "#,
        )
        .bind(&family.kk)
        .bind(&family.address)
        .bind(&family.rt)
        .bind(&family.rw)
        .bind(&family.kb)
        .bind(family.status_hamil)
        .bind(family.disability)
        .bind(family.putus_sekolah)
        .fetch_one(&mut **tx)
        .await?;

        Ok(map_family_row(&row))
    }

    pub async fn insert_persons(
        &self,
        tx: &mut Transaction<'_, Postgres>,
        persons: &[NewPerson],
    ) -> Result<Vec<PersonRow>, AppError> {
        if persons.is_empty() {
            return Ok(Vec::new());
        }

        let mut family_ids = Vec::with_capacity(persons.len());
        let mut names = Vec::with_capacity(persons.len());
        let mut niks = Vec::with_capacity(persons.len());
        let mut dobs = Vec::with_capacity(persons.len());
        let mut genders = Vec::with_capacity(persons.len());
        let mut disabilities = Vec::with_capacity(persons.len());
        let mut pendidikans = Vec::with_capacity(persons.len());
        let mut statuses = Vec::with_capacity(persons.len());
        let mut menikahs = Vec::with_capacity(persons.len());
        let mut pekerjaans = Vec::with_capacity(persons.len());

        for p in persons {
            family_ids.push(p.family_id.as_str());
            names.push(p.name.as_str());
            niks.push(p.nik.as_str());
            dobs.push(p.dob);
            genders.push(p.gender.as_str());
            disabilities.push(p.disability.as_str());
            pendidikans.push(p.pendidikan.as_str());
            statuses.push(p.status.as_str());
            menikahs.push(p.menikah.as_str());
            pekerjaans.push(p.pekerjaan.as_str());
        }

        let rows = sqlx::query(
            r#"
            INSERT INTO person (
                family_id, name, nik, dob, gender, disability, pendidikan, status, menikah, pekerjaan
            )
            SELECT * FROM UNNEST(
                $1::text[],
                $2::text[],
                $3::text[],
                $4::date[],
                $5::text[],
                $6::text[],
                $7::text[],
                $8::text[],
                $9::text[],
                $10::text[]
            )
            RETURNING id, family_id, name, nik, dob, gender, disability, pendidikan, status, menikah, pekerjaan
            "#,
        )
        .bind(&family_ids)
        .bind(&names)
        .bind(&niks)
        .bind(&dobs)
        .bind(&genders)
        .bind(&disabilities)
        .bind(&pendidikans)
        .bind(&statuses)
        .bind(&menikahs)
        .bind(&pekerjaans)
        .fetch_all(&mut **tx)
        .await?;

        Ok(rows.iter().map(map_person_row).collect())
    }

    pub async fn find_family_by_id(&self, id: i32) -> Result<Option<FamilyRow>, AppError> {
        self.find_family_by_id_conn(&mut *self.pool.acquire().await?, id)
            .await
    }

    pub async fn find_family_by_id_tx(
        &self,
        tx: &mut Transaction<'_, Postgres>,
        id: i32,
    ) -> Result<Option<FamilyRow>, AppError> {
        self.find_family_by_id_conn(tx, id).await
    }

    pub async fn lock_family_for_member_insert_tx(
        &self,
        tx: &mut Transaction<'_, Postgres>,
        id: i32,
    ) -> Result<Option<FamilyRow>, AppError> {
        let row = sqlx::query(
            r#"SELECT id, kk, address, rt, rw, kb, status_hamil, disability, putus_sekolah, updated_at
               FROM family WHERE id = $1 FOR UPDATE"#,
        ).bind(id).fetch_optional(&mut **tx).await?;
        Ok(row.as_ref().map(map_family_row))
    }

    pub async fn lock_family_by_kk_tx(
        &self,
        tx: &mut Transaction<'_, Postgres>,
        kk: &str,
    ) -> Result<Option<FamilyRow>, AppError> {
        let row = sqlx::query(
            r#"SELECT id, kk, address, rt, rw, kb, status_hamil, disability, putus_sekolah, updated_at
               FROM family WHERE kk = $1 FOR UPDATE"#,
        ).bind(kk).fetch_optional(&mut **tx).await?;
        Ok(row.as_ref().map(map_family_row))
    }

    pub async fn member_status_counts_tx(
        &self,
        tx: &mut Transaction<'_, Postgres>,
        kk: &str,
    ) -> Result<(i64, i64, i64), AppError> {
        let row = sqlx::query(
            r#"SELECT COUNT(*) AS total,
                      COUNT(*) FILTER (WHERE status = 'Kepala Keluarga') AS head_count,
                      COUNT(*) FILTER (WHERE status = 'Istri') AS wife_count
               FROM person WHERE family_id = $1"#,
        ).bind(kk).fetch_one(&mut **tx).await?;
        Ok((row.get("total"), row.get("head_count"), row.get("wife_count")))
    }

    async fn find_family_by_id_conn(
        &self,
        conn: &mut PgConnection,
        id: i32,
    ) -> Result<Option<FamilyRow>, AppError> {
        let row = sqlx::query(
            r#"
            SELECT id, kk, address, rt, rw, kb, status_hamil, disability, putus_sekolah, updated_at
            FROM family
            WHERE id = $1
            "#,
        )
        .bind(id)
        .fetch_optional(conn)
        .await?;

        Ok(row.as_ref().map(map_family_row))
    }

    pub async fn find_persons_by_family_kk(&self, kk: &str) -> Result<Vec<PersonRow>, AppError> {
        let rows = sqlx::query(
            r#"
            SELECT id, family_id, name, nik, dob, gender, disability, pendidikan, status, menikah, pekerjaan
            FROM person
            WHERE family_id = $1
            ORDER BY id
            "#,
        )
        .bind(kk)
        .fetch_all(&self.pool)
        .await?;

        Ok(rows.iter().map(map_person_row).collect())
    }

    pub async fn find_person_by_id_with_rw(
        &self,
        id: i32,
    ) -> Result<Option<(PersonRow, String)>, AppError> {
        self.find_person_by_id_with_rw_conn(&mut *self.pool.acquire().await?, id)
            .await
    }

    pub async fn find_person_by_id_with_rw_tx(
        &self,
        tx: &mut Transaction<'_, Postgres>,
        id: i32,
    ) -> Result<Option<(PersonRow, String)>, AppError> {
        self.find_person_by_id_with_rw_conn(tx, id).await
    }

    async fn find_person_by_id_with_rw_conn(
        &self,
        conn: &mut PgConnection,
        id: i32,
    ) -> Result<Option<(PersonRow, String)>, AppError> {
        let row = sqlx::query(
            r#"
            SELECT
                p.id,
                p.family_id,
                p.name,
                p.nik,
                p.dob,
                p.gender,
                p.disability,
                p.pendidikan,
                p.status,
                p.menikah,
                p.pekerjaan,
                f.rw
            FROM person p
            JOIN family f ON f.kk = p.family_id
            WHERE p.id = $1
            "#,
        )
        .bind(id)
        .fetch_optional(conn)
        .await?;

        Ok(row.map(|r| {
            let rw: String = r.get("rw");
            (map_person_row(&r), rw)
        }))
    }

    pub async fn update_family(
        &self,
        tx: &mut Transaction<'_, Postgres>,
        id: i32,
        fields: &UpdateFamilyFields,
    ) -> Result<Option<FamilyRow>, AppError> {
        let row = sqlx::query(
            r#"
            UPDATE family
            SET rt = $2,
                address = $3,
                kb = $4,
                status_hamil = $5,
                updated_at = NOW()
            WHERE id = $1
            RETURNING id, kk, address, rt, rw, kb, status_hamil, disability, putus_sekolah, updated_at
            "#,
        )
        .bind(id)
        .bind(&fields.rt)
        .bind(&fields.address)
        .bind(&fields.kb)
        .bind(fields.status_hamil)
        .fetch_optional(&mut **tx)
        .await?;

        Ok(row.as_ref().map(map_family_row))
    }

    pub async fn update_person(
        &self,
        tx: &mut Transaction<'_, Postgres>,
        id: i32,
        fields: &UpdatePersonFields,
    ) -> Result<Option<PersonRow>, AppError> {
        let row = sqlx::query(
            r#"
            UPDATE person
            SET name = $2,
                nik = $3,
                dob = $4,
                gender = $5,
                disability = $6,
                pendidikan = $7,
                status = $8,
                menikah = $9,
                pekerjaan = $10
            WHERE id = $1
            RETURNING id, family_id, name, nik, dob, gender, disability, pendidikan, status, menikah, pekerjaan
            "#,
        )
        .bind(id)
        .bind(&fields.name)
        .bind(&fields.nik)
        .bind(fields.dob)
        .bind(&fields.gender)
        .bind(&fields.disability)
        .bind(&fields.pendidikan)
        .bind(&fields.status)
        .bind(&fields.menikah)
        .bind(&fields.pekerjaan)
        .fetch_optional(&mut **tx)
        .await?;

        Ok(row.as_ref().map(map_person_row))
    }

    pub async fn delete_person(
        &self,
        tx: &mut Transaction<'_, Postgres>,
        id: i32,
    ) -> Result<Option<String>, AppError> {
        let row = sqlx::query(
            r#"
            DELETE FROM person
            WHERE id = $1
            RETURNING family_id
            "#,
        )
        .bind(id)
        .fetch_optional(&mut **tx)
        .await?;

        Ok(row.map(|r| r.get::<String, _>("family_id").trim().to_string()))
    }

    pub async fn delete_family(
        &self,
        tx: &mut Transaction<'_, Postgres>,
        id: i32,
    ) -> Result<Option<String>, AppError> {
        let row = sqlx::query(
            r#"
            DELETE FROM family
            WHERE id = $1
            RETURNING rw
            "#,
        )
        .bind(id)
        .fetch_optional(&mut **tx)
        .await?;

        Ok(row.map(|r| r.get("rw")))
    }

    pub async fn recompute_family_flags(
        &self,
        tx: &mut Transaction<'_, Postgres>,
        kk: &str,
    ) -> Result<(), AppError> {
        sqlx::query(
            r#"
            UPDATE family
            SET disability = EXISTS (
                    SELECT 1 FROM person WHERE family_id = $1 AND disability <> 'Tidak'
                ),
                putus_sekolah = EXISTS (
                    SELECT 1 FROM person WHERE family_id = $1 AND pendidikan = 'Putus Sekolah'
                ),
                updated_at = NOW()
            WHERE kk = $1
            "#,
        )
        .bind(kk)
        .execute(&mut **tx)
        .await?;
        Ok(())
    }
}

fn map_family_row(r: &sqlx::postgres::PgRow) -> FamilyRow {
    let kk: String = r.get("kk");
    FamilyRow {
        id: r.get("id"),
        kk: kk.trim().to_string(),
        address: r.get("address"),
        rt: r.get("rt"),
        rw: r.get("rw"),
        kb: r.get("kb"),
        status_hamil: r.get("status_hamil"),
        disability: r.get("disability"),
        putus_sekolah: r.get("putus_sekolah"),
        updated_at: r.get("updated_at"),
    }
}

fn map_person_row(r: &sqlx::postgres::PgRow) -> PersonRow {
    let family_id: String = r.get("family_id");
    let nik: String = r.get("nik");
    PersonRow {
        id: r.get("id"),
        family_id: family_id.trim().to_string(),
        name: r.get("name"),
        nik: nik.trim().to_string(),
        dob: r.get("dob"),
        gender: r.get("gender"),
        disability: r.get("disability"),
        pendidikan: r.get("pendidikan"),
        status: r.get("status"),
        menikah: r.get("menikah"),
        pekerjaan: r.get("pekerjaan"),
    }
}
