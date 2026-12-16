Our records office is specifying an electronic document archive.

The archive system has three main parts. An ingest gateway accepts uploads from staff; it takes files up to a maximum upload size of 2 GB. A record store keeps the documents: it has a storage capacity of 40 TB and holds each record for 10 retention years. An index service answers searches, with a maximum query latency of 200 ms.

Documents are passed around inside the archive by reference: what travels between components is a document interface carrying a text document id. The gateway hands each accepted document onward through its forward output, which is wired to the record store's intake, so everything that is uploaded ends up in the store.

There are two requirements. REQ-ARCH-001 (retention): the archive shall keep every record for at least 10 years; the record store is responsible for this one. REQ-ARCH-002 (search latency): a search shall return within 200 ms; the index service is responsible for it.
