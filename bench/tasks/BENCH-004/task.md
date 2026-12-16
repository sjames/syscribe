---
id: BENCH-004
domain: Information Management
difficulty: 2
constructs: [PortDef, PartDef, Requirement]
---

A records office is specifying an electronic document archive.

Documents travel between parts through a `DocumentPort` port definition, which has a String
attribute `documentId`.

An `IngestGateway` part definition accepts uploads. It has a port `forward` typed by
`DocumentPort` and a Real attribute `maxUploadSize` of 2 GB.

A `RecordStore` part definition keeps the documents. It has a port `intake` typed by
`DocumentPort`, a Real attribute `storageCapacity` of 40 TB and an Integer attribute
`retentionYears` of 10.

An `IndexService` part definition answers searches. It has a Real attribute `maxQueryLatency` of
200 ms.

The `ArchiveSystem` part definition is made of the parts `gateway` (typed by `IngestGateway`),
`store` (typed by `RecordStore`) and `index` (typed by `IndexService`). The gateway's `forward`
port is connected to the store's `intake` port.

Two requirements: `REQ-ARCH-001` ("Retention"), the archive shall keep every record for at least
10 years, satisfied by `RecordStore`; and `REQ-ARCH-002` ("Search latency"), a search shall
return within 200 ms, satisfied by `IndexService`.
