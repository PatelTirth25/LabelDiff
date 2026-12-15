# Backup and restore

Use PostgreSQL 17 client tools and `age`. Store paired database-and-evidence archives in private storage. Keep the `age` identity offline from the application server and store only the recipient on the backup host. For real data, put the scratch directory on encrypted storage with access restricted to the operator.

## Capture

Stop API writers, import commands, and workers for the duration of a capture. The database dump and evidence snapshot must describe the same state. With writers stopped, the command reads referenced image hashes, verifies the original objects, includes the previews, and writes the encrypted archive atomically. An unreferenced file does not enter the backup. An archive with missing evidence fails before publication.

Set explicit libpq settings such as `PGHOST`, `PGDATABASE`, and `PGUSER`. Use a restricted `.pgpass` or password agent when authentication requires it. Keep the archive filename unique and record its run date and release revision outside the archive. [PostgreSQL dump documentation](https://www.postgresql.org/docs/17/app-pgdump.html) · [age manual](https://github.com/FiloSottile/age/blob/main/doc/age.1.ronn)

```sh
python3 scripts/backup.py create --archive daily/2026-12-15.age \
  --evidence "$EVIDENCE_DIR" --scratch /path/to/encrypted-scratch \
  --recipient "$LABELDIFF_BACKUP_RECIPIENT"
```

For hosted evidence, pin or quiesce the private object store and materialize the matching checksummed JPEG/PNG objects in encrypted scratch. Keep the object bucket private with versioning and provider encryption, and store encrypted backup archives in a separate restricted bucket or account. Keep daily copies for seven days and weekly copies for 28 days, pending retention sign-off. Configure those windows using object lifecycle policies. Transfer only completed encrypted archives under the approved operating agreement.

## Restore into an isolated target

Provision an empty PostgreSQL database on a separate server or isolated cluster, with the application roles and PostgreSQL extensions available. Point libpq at the restore target and choose a new evidence directory. Keep the gateway and worker stopped. Only restore an archive from the trusted backup location. Encryption protects archive contents and integrity. Control write access to the archive repository to establish provenance.

```sh
python3 scripts/backup.py restore --archive daily/2026-12-15.age \
  --evidence /path/to/new-evidence --scratch /path/to/encrypted-scratch \
  --identity /path/to/offline-recovery-identity
```

The restore rejects nonempty databases and existing evidence directories. It verifies the archive and per-object checksums, imports PostgreSQL in one transaction, and compares known counts and evidence references. Start only the matching release and verify public previews, owner access, and the absence of private public access. Apply account withdrawals, deletion requests, and source-rights changes made after the backup before allowing anyone to use a restored service. [PostgreSQL restore documentation](https://www.postgresql.org/docs/17/app-pgrestore.html)

| Failure | Response |
| --- | --- |
| Missing preview or invalid evidence hash | Keep the last verified backup and investigate the evidence store before recapturing. |
| Damaged archive or wrong identity | Authenticate a different stored copy or locate the offline recovery identity. |
| Database or role mismatch | Reprovision an empty target with compatible major version and required extensions. |
| Interrupted restore or count mismatch | Keep the target offline and use a fresh target for the next attempt. The command can leave its newly created evidence directory for inspection. |
| Lost recovery identity | Recover its separately stored copy. Record an unrecoverable gap if no identity opens the archive. |

Run `make test-operations` regularly and after changing the schema, proxy, or storage. Measure elapsed restore and verification time on representative data before setting a recovery-time objective. A daily capture schedule targets up to 24 hours of potential data loss before backup completion. There is no point-in-time recovery in this file backup procedure.
