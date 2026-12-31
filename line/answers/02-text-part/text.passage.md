Northline Press locks each tile bundle before write passes begin. Every build worker inspects the lock file before opening an existing sheet, so concurrent jobs never overwrite completed outputs.

Run a clean verification build in the local workspace after changing lock settings.
