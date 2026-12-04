# R's numbers behind the three statistical layers of a plot (release 0.10.0, step 46g):
# `histogram`, `density` and `boxplot`. Until this step the tests of the layers held them to
# figures of R typed into the tests; this file holds them, on four series, so that the
# validation record measures a deviation for each layer on more than one dataset.
#
# The histogram: the number of bins is `nclass.Sturges`, `nclass.scott` or `nclass.FD`, the
# bins are of one width from the smallest value to the largest, each closed on the left and
# the last on both sides, and the counts, densities and mid-points are those of `hist` on
# those breaks.
#
# The density: the bandwidth is `bw.nrd0`, and the 512 places are those of `density`, three
# bandwidths beyond the smallest and the largest value. The heights are the mean of the
# kernel over the values, computed directly from the kernel's formula as `density.default`
# writes it. They are not `density()$y`, which R gets by binning the values and a fast
# Fourier transform and which is an approximation of that mean: on these four series R's
# two answers stand between 1e-6 and 7e-3 apart (R 4.6.0), the widest under the rectangular
# kernel. That distance is not written to the file, since it is not the same on every
# platform.
#
# The box plot: `boxplot.stats`, its five numbers and the values beyond the whiskers.
#
# Run with `Rscript tests/reference/r/plot_layers.R`.
source(file.path(dirname(sub("^--file=", "", commandArgs(FALSE)[grepl("^--file=", commandArgs(FALSE))])), "common.R"))

wages <- read_dataset(file.path(here(), "..", "..", "datasets", "wages_large.csv"))
series <- list(
  list(label = "the 200 values of the series", values = sapply(1:200, function(i) (i * 37) %% 101 + (i %% 7) * 0.25)),
  list(label = "the 57 values of the series", values = sapply(1:57, function(i) ((i * i) %% 23) / 4 + i / 100)),
  list(label = "wage of the large wages file", values = wages$wage[!is.na(wages$wage)]),
  list(label = "hours of the large wages file", values = wages$hours[!is.na(wages$hours)])
)

kernel_height <- function(kernel, bw, d) {
  ax <- abs(d)
  switch(kernel,
    gaussian = dnorm(d, sd = bw),
    rectangular = { a <- bw * sqrt(3); ifelse(ax < a, 0.5 / a, 0) },
    triangular = { a <- bw * sqrt(6); ifelse(ax < a, (1 - ax / a) / a, 0) },
    epanechnikov = { a <- bw * sqrt(5); ifelse(ax < a, 3 / 4 * (1 - (ax / a)^2) / a, 0) },
    biweight = { a <- bw * sqrt(7); ifelse(ax < a, 15 / 16 * (1 - (ax / a)^2)^2 / a, 0) },
    cosine = { a <- bw / sqrt(1 / 3 - 2 / pi^2); ifelse(ax < a, (1 + cos(pi * d / a)) / (2 * a), 0) }
  )
}

# Every seventh of the 512 places, the first and the last among them.
shown <- seq(1, 512, by = 7)

cases <- list()
for (s in series) {
  x <- s$values
  histograms <- list()
  for (rule in c("sturges", "scott", "fd")) {
    k <- switch(rule, sturges = nclass.Sturges(x), scott = nclass.scott(x), fd = nclass.FD(x))
    breaks <- seq(min(x), max(x), length.out = k + 1)
    h <- hist(x, breaks = breaks, right = FALSE, include.lowest = TRUE, plot = FALSE)
    histograms[[rule]] <- list(
      bins = as.integer(k), from = num(min(x)), to = num(max(x)), width = num((max(x) - min(x)) / k),
      counts = as.list(as.integer(h$counts)), density = as.list(num(h$density)),
      fraction = as.list(num(h$counts / length(x))), mids = as.list(num(h$mids))
    )
  }
  densities <- list()
  for (kernel in c("gaussian", "epanechnikov", "rectangular", "triangular", "biweight", "cosine")) {
    d <- density(x, kernel = kernel)
    places <- d$x[shown]
    direct <- sapply(places, function(p) mean(kernel_height(kernel, d$bw, p - x)))
    densities[[kernel]] <- list(
      bandwidth = num(d$bw), from = num(d$x[1]), to = num(d$x[512]),
      places = as.list(as.integer(shown)), at = as.list(num(places)), height = as.list(num(direct))
    )
  }
  b <- boxplot.stats(x)
  cases[[length(cases) + 1]] <- list(
    label = s$label, n = length(x), histogram = histograms, density = densities,
    box = list(stats = as.list(num(b$stats)), n_beyond = length(b$out), beyond = as.list(num(sort(b$out))))
  )
}

write_json(list(reference = reference_block(), cases = cases), file.path(here(), "plot_layers.json"))
