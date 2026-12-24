# Write the three files of the sample project `samples/replication` (release 0.11.0, step 65),
# each in the format of the program a co-author of the study would send it from:
#
#   data/survey.dta      the survey of workers, as Stata writes it (haven 2.5.5): a variable
#                        label on each variable, value labels on `female`, and a wage the
#                        worker refused to give stored as Stata's missing code `.a`;
#   data/regions.xlsx    the unemployment rate of each region, as a statistics office publishes
#                        it (openxlsx 4.2.8.1): a sheet a year, a title and a source line above
#                        the table, the names of its columns in words, and the statistics
#                        office as its author, since openxlsx would write the name of the
#                        account it runs under;
#   data/firms.parquet   the register of firms, as R writes it (arrow 24.0.0), the sector a
#                        factor.
#
# The data are made up, so that the answer is known: the elasticity of the wage with respect to
# the regional unemployment rate is -0.10, the wage curve of the literature. Each file is
# written only when it is not there, so that the kept bytes stay those the sample's stored
# output and R's reference (`tests/reference/r/replication.R`) were made from; a workbook
# carries the time it was written, and would differ on every run.
# Run with `Rscript samples/replication/make_data.R`, R 4.6.0.
suppressPackageStartupMessages({
  library(haven)
  library(openxlsx)
  library(arrow)
})
args <- commandArgs(trailingOnly = FALSE)
here <- dirname(normalizePath(sub("^--file=", "", args[grepl("^--file=", args)])[1]))
data <- file.path(here, "data")
dir.create(data, showWarnings = FALSE)
at <- function(name) file.path(data, name)

RNGkind("Mersenne-Twister", "Inversion", "Rejection")
set.seed(20261224)

# Forty regions, each with its rate in two years, in per cent of the labour force.
regions <- 40L
rate_2024 <- round(runif(regions, 2.5, 14), 1)
rate_2025 <- round(pmin(16, pmax(2, rate_2024 + rnorm(regions, 0, 0.6))), 1)
region_effect <- rnorm(regions, 0, 0.05)

# Two hundred and fifty firms, each in one region, with its size and sector.
firms <- 250L
firm_region <- sample.int(regions, firms, replace = TRUE)
size <- as.integer(pmax(2, round(exp(rnorm(firms, 3.8, 1.1)))))
sector <- factor(sample(c("manufacturing", "services", "public"), firms, replace = TRUE,
                        prob = c(0.3, 0.5, 0.2)),
                 levels = c("manufacturing", "services", "public"))
sector_effect <- c(manufacturing = 0, services = -0.06, public = 0.03)

# Two thousand workers, each at a firm; the wage is hourly, in euros.
workers <- 2000L
firm <- sample.int(firms, workers, replace = TRUE)
educ <- as.integer(pmin(20, pmax(8, round(rnorm(workers, 13, 2.5)))))
exper <- sample(0:40, workers, replace = TRUE)
female <- as.integer(runif(workers) < 0.48)
region <- firm_region[firm]
lwage <- 2.2 + 0.08 * educ + 0.03 * exper - 0.0005 * exper^2 - 0.12 * female -
  0.10 * log(rate_2025[region]) + 0.05 * log(size[firm]) +
  sector_effect[as.character(sector[firm])] + region_effect[region] + rnorm(workers, 0, 0.35)
wage <- round(exp(lwage), 2)
refused <- runif(workers) < 0.03

if (!file.exists(at("survey.dta"))) {
  wage_kept <- wage
  wage_kept[refused] <- tagged_na("a")
  survey <- data.frame(
    worker = seq_len(workers),
    firm = 1000L + firm,
    region = region,
    wage = labelled(wage_kept, c(refused = tagged_na("a")), label = "Hourly wage, euros"),
    educ = educ,
    exper = exper,
    female = labelled(female, c(male = 0L, female = 1L), label = "Female")
  )
  attr(survey$worker, "label") <- "Worker"
  attr(survey$firm, "label") <- "Firm"
  attr(survey$region, "label") <- "Region of the firm"
  attr(survey$educ, "label") <- "Years of education"
  attr(survey$exper, "label") <- "Years of experience"
  write_dta(survey, at("survey.dta"), version = 15, label = "Survey of workers, 2025")
}

if (!file.exists(at("regions.xlsx"))) {
  book <- createWorkbook(creator = "The statistics office")
  for (year in c("2024", "2025")) {
    addWorksheet(book, year)
    writeData(book, year, sprintf("Unemployment rate by region, %s, annual average", year),
              startRow = 1)
    writeData(book, year, "Per cent of the labour force. Source: the statistics office.",
              startRow = 2)
    rate <- if (year == "2024") rate_2024 else rate_2025
    table <- data.frame(seq_len(regions), sprintf("Region %02d", seq_len(regions)), rate)
    names(table) <- c("Region", "Name", "Unemployment rate (%)")
    writeData(book, year, table, startRow = 4)
  }
  saveWorkbook(book, at("regions.xlsx"))
}

if (!file.exists(at("firms.parquet"))) {
  write_parquet(data.frame(firm = 1000L + seq_len(firms), size = size, sector = sector),
                at("firms.parquet"))
}
