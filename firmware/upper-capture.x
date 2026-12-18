/* Keep the SCP/FCP/AFC handlers in upper. QC and shared wire routines
 * stay in main to keep all six BMP sectors free of executable code. */
*(.text.*_21single_wire_protocols3scp* .text.*_21single_wire_protocols3fcp* .text.*_21single_wire_protocols3afc*);
