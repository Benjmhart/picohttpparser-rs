# picohttpparser-rs differential fuzz target

Run the C-oracle differential target on the checked-in seed corpus and dictionary:
cargo +nightly fuzz run differential ../../../corpora/picohttpparser-rs/seeds -- -dict=../../../corpora/picohttpparser-rs/picohttpparser-rs.dict
