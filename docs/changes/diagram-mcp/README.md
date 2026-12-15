# Recreating provider diagrams through MCP

The evaluation starts with two editor screenshots: [AWS](../cloud-examples/evidence/aws-light.png) and [Azure](../cloud-examples/evidence/azure-light.png). Each model received its own directory and the same task: recreate both drawings using only the screenshots, tool discovery and MCP calls. Inspect and export each result. The models could render their own SVGs to check the artwork. They had no template tool or access to the reference source in the task instructions.

## Replay

Install **Packs → Cloud** once. From the repository root, run `cargo +1.100.0 build --bins` and `scripts/replay-diagrams.sh`. The script uses `uv` and `rsvg-convert` and prints the temporary output directory. Set `DIAGRAM_MCP_BIN` to test a packaged executable. Each JSON file here is a model's `save` request. The client uses stdio `initialize`, `notifications/initialized` and `tools/call`.

The scorer opens the saved files and exported SVGs through the editor's file loader and checks that both recover the same editable graph. It matches labels ignoring whitespace and case, pairing repeated EC2 labels by nearest position. It checks immediate parents, directed endpoints and exact stencil identities. Placement counts node centres within 0.06 Euclidean distance after normalising each axis to the outer frame. It does not score frame sizes, edge text hidden at the screenshot zoom, colours or connector bends. The renders show those differences.

## What changed during evaluation

The first `inspect` revealed that transient measurements disappeared on save. After reopening, even large frames were 160×56. The shared document constructor now preserves the dimensions. The revised prompts explain absolute coordinates, 144×96 service cells, dashed frames, six-digit colours and the automatic 8% fill. Search guidance asks models to compare duplicates in an export: choosing a branded alias by name gave Terra the wrong Service Bus artwork.
