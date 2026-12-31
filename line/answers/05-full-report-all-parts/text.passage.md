Northline Press locks each tile bundle during write passes to protect concurrent builds. Every worker checks the active lock file before opening an existing sheet, so completed pages stay intact.
