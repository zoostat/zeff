# Sources of the files of kinds `import` does not read

Every file in this folder, where it comes from and under what terms. A file copied from outside the project is listed with its source and licence before it is committed.

These are true files of kinds that `import` names and does not read (open decision #464; release 0.12.0, step 12c): the tests hold the reader to what other programs write, and not only to bytes laid out by hand.

| File | Source | Terms |
| --- | --- | --- |
| `table.dbf` | A dBase table of five rows and three variables, written by the R package `foreign` 0.8.91 (`write.dbf`) from the frame that `make.R` makes | The project's own (Apache-2.0) |
| `points.shp`, `points.shx`, `points.dbf` | A shapefile of five points, its index and the dBase table of its attributes, written by the R package `sf` 1.1.1 (GDAL 3.8.5) from the same frame | The project's own (Apache-2.0) |
| `grid_classic.nc` | A netCDF file of the classic layout, four by three values, written by the R package `ncdf4` 1.24 (netCDF 4.9.2) | The project's own (Apache-2.0) |
| `grid_hdf5.nc` | The same values as a netCDF file of the fourth version, which is an HDF5 file, written by `ncdf4` with `force_v4 = TRUE` | The project's own (Apache-2.0) |

The data are made up in `make.R`; no file here holds data from outside the project. The files are kept as they were written on 1 January 2027 and are not made again by CI, whose R library does not hold these packages: `Rscript tests/reference/kinds/make.R <folder>` writes them afresh into a folder of one's choosing, where the packages are installed. A file made again may differ in the bytes that hold the day it was written.

No program is kept here. The tests read the test program itself, which is a program of the machine they run on, and lay out the first bytes of a Windows program by hand.
