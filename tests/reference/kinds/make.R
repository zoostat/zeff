# Writes the files of this folder afresh, into the folder named on the command line:
# `Rscript tests/reference/kinds/make.R <folder>`. See SOURCES.md. The packages `foreign`,
# `sf` and `ncdf4` are needed; CI does not run this script, and the files are kept as written.
args <- commandArgs(trailingOnly = TRUE)
if (length(args) != 1) stop("name the folder to write into")
d <- args[1]
dir.create(d, showWarnings = FALSE, recursive = TRUE)

frame <- data.frame(id = 1:5, rain = c(2.5, 0, 11.25, 3, 7),
                    district = c("Pune", "Nashik", "Nagpur", "Thane", "Satara"),
                    stringsAsFactors = FALSE)

# A dBase table.
foreign::write.dbf(frame, file.path(d, "table.dbf"))

# A shapefile of points, with its index and the table of its attributes.
suppressPackageStartupMessages(library(sf))
points <- st_as_sf(frame, coords = c("id", "rain"), crs = 4326)
suppressWarnings(st_write(points, file.path(d, "points.shp"), quiet = TRUE, delete_dsn = TRUE))
unlink(file.path(d, "points.prj"))

# A netCDF file of the classic layout, and one of the fourth version, which is an HDF5 file.
library(ncdf4)
for (version in c(3, 4)) {
  x <- ncdim_def("x", "", 1:4)
  t <- ncdim_def("t", "", 1:3)
  rain <- ncvar_def("rain", "mm", list(x, t), -1)
  path <- file.path(d, if (version == 3) "grid_classic.nc" else "grid_hdf5.nc")
  if (file.exists(path)) file.remove(path)
  nc <- nc_create(path, rain, force_v4 = (version == 4))
  ncvar_put(nc, rain, matrix(1:12, 4, 3))
  nc_close(nc)
}
