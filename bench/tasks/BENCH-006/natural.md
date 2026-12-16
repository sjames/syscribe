An industrial site needs a small wired sensor network with a cellular backhaul.

The site network consists of a sensor node, a switch and a gateway (node, sw and gw on our drawings). Wired links are Ethernet, characterised by a bit rate; the cellular link is characterised by its APN, a text value.

The sensor node is a wired field device with one Ethernet socket (eth) and a report interval of 5 s. The switch is an unmanaged industrial switch with 8 sockets in total and a switching capacity of 16 Gbit/s; it has an Ethernet uplink and an Ethernet downlink. The gateway has a LAN side on Ethernet, a WAN side on the cellular link, and a maximum throughput of 100 Mbit/s.

The node's Ethernet is cabled to the switch downlink, and the switch uplink to the gateway's LAN side.

REQ-NET-001 (backhaul throughput): the gateway shall forward at least 100 Mbit/s; the gateway is responsible for it. REQ-NET-002 (reporting interval): every sensor node shall report at least every 5 s; the sensor node is responsible for it.

Test case TC-NET-001 (gateway throughput), at test level L3, checks REQ-NET-001: with a saturated LAN, traffic is forwarded for 60 s and the mean throughput must be at least 100 Mbit/s.
