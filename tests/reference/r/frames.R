# R's answers for the frame verbs of release 0.2.0 (steps 15 and 16) on tests/datasets/wages.csv
# and wages_large.csv: the rows head and tail show, the rows where keeps, and the order sort gives
# (stable, NA last, text by code point as Zeff sorts it: R's radix method in the C locale). Row
# numbers are 1-based positions in the file. Run with `Rscript tests/reference/r/frames.R`.
#
# From release 0.10.0, step 46b2, the file also holds R's answers on both files for select, drop,
# rename, add, update and label, and for where on the small file, so that the validation record
# compares each of them with another program on two datasets. Only what every platform writes
# alike is held: names, counts, whole numbers, and numbers that are one multiplication or one
# division of two values read from the file, at 15 digits.
source(file.path(dirname(sub("^--file=", "", commandArgs(FALSE)[grepl("^--file=", commandArgs(FALSE))])), "common.R"))

root <- normalizePath(file.path(here(), "..", "..", ".."))

frame_reference <- function(d, keys) {
  n <- nrow(d)
  out <- list(
    n_rows = n,
    n_cols = ncol(d),
    variables = as.list(names(d)),
    head_3 = as.list(seq_len(min(3, n))),
    tail_3 = as.list(if (n == 0) integer(0) else seq.int(max(1, n - 2), n)),
    head_10 = as.list(seq_len(min(10, n))),
    tail_10 = as.list(if (n == 0) integer(0) else seq.int(max(1, n - 9), n))
  )
  sorts <- list()
  for (key in keys) {
    for (direction in c("asc", "desc")) {
      # order() with method = "radix" is stable and sorts text by code point; NA rows come last
      # in both directions, as Zeff's sort puts them.
      o <- order(d[[key]], decreasing = (direction == "desc"), na.last = TRUE, method = "radix")
      sorts[[paste0(key, "_", direction)]] <- list(
        first_10 = as.list(as.integer(head(o, 10))),
        last_10 = as.list(as.integer(tail(o, 10)))
      )
    }
  }
  out$sort <- sorts
  out
}

wages <- read_dataset(file.path(root, "tests", "datasets", "wages.csv"))
large <- read_dataset(file.path(root, "tests", "datasets", "wages_large.csv"))

large_ref <- frame_reference(large, c("wage", "hours", "region", "educ"))
# Two keys: region by code point, then wage within the region, both ascending.
o <- order(large$region, large$wage, na.last = TRUE, method = "radix")
large_ref$sort[["region_then_wage_asc"]] <- list(first_10 = as.list(as.integer(head(o, 10))),
                                                 last_10 = as.list(as.integer(tail(o, 10))))
# where: rows whose condition is true; rows with NA in the condition are dropped and counted.
kept <- which(!is.na(large$hours) & large$hours > 40)
large_ref$where <- list(
  hours_over_40 = list(count = length(kept), first_10 = as.list(as.integer(head(kept, 10))),
                       na_dropped = sum(is.na(large$hours))),
  female = list(count = sum(large$female %in% c("true", TRUE)), na_dropped = 0L),
  educ_at_least_16_and_wage_under_20 = list(
    count = sum(large$educ >= 16 & large$wage < 20),
    first_10 = as.list(as.integer(head(which(large$educ >= 16 & large$wage < 20), 10))),
    na_dropped = 0L
  )
)

# recode (release 0.4.0, step 6). R's `levels<-` merges levels in place, the merged level standing
# where the first of its old levels stood, which is the rule of question 6 of the release; values
# are mapped by match; a labelled Int's labels follow their codes by the rule written out in
# follow_labels (a code merged into another keeps the label of the first of its old codes). The C
# locale sorts the levels by bytes, as Zeff sorts by code point.
Sys.setlocale("LC_COLLATE", "C")
region <- factor(large$region)
merge_levels <- function(f, from, to) {
  l <- levels(f)
  l[l %in% from] <- to
  levels(f) <- l
  f
}
codes_and_counts <- function(f) {
  list(levels = as.list(levels(f)), first_20 = as.list(as.integer(f)[1:20]),
       counts = as.list(as.integer(table(f))))
}
educ <- large$educ
keys <- c(20L, 12L)
values <- c(19L, 10L)
educ2 <- ifelse(educ %in% keys, values[match(educ, keys)], educ)
hours2 <- large$hours
hours2[is.na(hours2)] <- 0
follow_labels <- function(labels, from, to) {
  codes <- as.integer(names(labels))
  out <- character(0)
  for (i in order(codes)) {
    code <- codes[i]
    new <- if (code %in% from) to[match(code, from)] else code
    if (!is.na(new) && !(as.character(new) %in% names(out))) out[as.character(new)] <- labels[[i]]
  }
  as.list(out[order(as.integer(names(out)))])
}
female_labels <- c("0" = "male", "1" = "female")
large_ref$recode <- list(
  region_europe = codes_and_counts(merge_levels(region, c("Zürich", "Łódź"), "Europe")),
  region_tokyo = codes_and_counts(merge_levels(region, "東京", "Tokyo")),
  region_into_quebec = codes_and_counts(merge_levels(region, "Łódź", "Québec")),
  educ_20_to_19_12_to_10 = list(first_20 = as.list(as.integer(educ2[1:20])), changed = sum(educ2 != educ)),
  hours_na_to_0 = list(changed = sum(is.na(large$hours)), first_20 = as.list(num(hours2[1:20]))),
  labels = list(
    move_0_to_2 = follow_labels(female_labels, 0L, 2L),
    merge_1_into_0 = follow_labels(female_labels, 1L, 0L),
    swap = follow_labels(female_labels, c(0L, 1L), c(1L, 0L))
  )
)

# ----- select, drop, rename, add, update, where on the small file, and label (release 0.10.0,
# step 46b2) -----

# What a frame holds, in what both programs write exactly: the counts of its rows and variables,
# the names in order, the values present in each variable, and the sum of each variable of whole
# numbers. The sums stand in an array beside the array of their names, since a JSON reader may
# sort the keys of an object.
shape_of <- function(d) {
  whole <- names(d)[vapply(d, is.integer, TRUE)]
  list(
    n_rows = nrow(d),
    n_cols = ncol(d),
    variables = as.list(names(d)),
    non_missing = as.list(unname(vapply(d, function(x) sum(!is.na(x)), 1L))),
    whole = as.list(whole),
    whole_sums = as.list(unname(vapply(whole, function(v) sum(d[[v]], na.rm = TRUE), 1L)))
  )
}
# select: the variables named, in the order named; a range `a..b` is every variable from a to b by
# position. drop: every variable but those named. rename: the new name where the old one stood.
between <- function(d, a, b) names(d)[match(a, names(d)):match(b, names(d))]
kept <- function(d, vars) shape_of(d[, vars, drop = FALSE])
dropped <- function(d, vars) shape_of(d[, setdiff(names(d), vars), drop = FALSE])
renamed <- function(d, new, old) {
  names(d)[match(old, names(d))] <- new
  shape_of(d)
}

# The values of a number variable: the first twenty and the last ten at 15 digits, the count of NA,
# and one whole number that every row enters, the sum of the values times `scale`, each rounded.
# The scale is chosen so that each product is a whole number but for the last bit (100 for a wage
# times hours, 1000 for a wage over ten, 1 for whole numbers), so the rounding never meets a half.
values_of <- function(x, scale = 1L) {
  list(
    first_20 = as.list(num(head(x, 20))),
    last_10 = as.list(num(tail(x, 10))),
    n_missing = sum(is.na(x)),
    scale = scale,
    scaled_sum = as.integer(sum(round(x * scale), na.rm = TRUE))
  )
}
# The values of a true-or-false variable: the first twenty as Zeff writes them, and the counts.
truth_of <- function(x) {
  list(
    first_20 = as.list(ifelse(is.na(head(x, 20)), "NA", ifelse(head(x, 20), "true", "false"))),
    n_true = sum(x, na.rm = TRUE),
    n_false = sum(!x, na.rm = TRUE),
    n_missing = sum(is.na(x))
  )
}

# add: new variables from expressions over the variables both files have, as dplyr's mutate
# computes them: a product that is NA where hours is NA, a later definition that uses an earlier
# one, whole numbers with and without NA, a comparison with and without NA, and a definition that
# replaces the variable of its name.
add_reference <- function(d) {
  pay <- d$wage * d$hours
  list(
    variables = as.list(c(names(d), "pay", "double", "twice", "following", "high", "long")),
    pay = values_of(pay, 100L),
    double = values_of(pay * 2, 100L),
    twice = values_of(d$hours * 2L),
    following = values_of(d$id + 1L),
    high = truth_of(d$wage > 20),
    long = truth_of(d$hours > 36),
    wage_over_10 = c(list(variables = as.list(names(d))), values_of(d$wage / 10, 1000L))
  )
}

# update: the values of a variable changed in the rows where the condition is true. A row where
# the condition is NA is left as it was, as Zeff leaves it and counts it in a note. R's own
# `x[cond] <- value` leaves such a row too when the value is one number, and refuses the NA when
# the value is a vector, so the rule is written out with `hit` for both. `changed` is the count
# of the rows whose value is no longer what it was.
update_reference <- function(d) {
  changed <- function(old, new) sum(is.na(old) != is.na(new) | (!is.na(old) & !is.na(new) & old != new))
  case <- function(old, cond, value, scale = 1L) {
    hit <- !is.na(cond) & cond
    new <- old
    new[hit] <- if (length(value) == 1) value else value[hit]
    c(values_of(new, scale), list(changed = changed(old, new), na_left = sum(is.na(cond))))
  }
  every <- rep(TRUE, nrow(d))
  list(
    hours_40_where_missing = case(d$hours, is.na(d$hours), 40L),
    wage_doubled_where_hours_over_36 = case(d$wage, d$hours > 36, d$wage * 2, 100L),
    wage_0_where_hours_over_40 = case(d$wage, d$hours > 40, 0, 100L),
    wage_na_where_wage_over_30 = case(d$wage, d$wage > 30, NA_real_, 100L),
    hours_plus_1_everywhere = case(d$hours, every, d$hours + 1L)
  )
}

# where: the rows whose condition is true, by their positions; a row where the condition is NA is
# dropped and counted. `|` and `&` are three-valued in R as `||` and `&&` are in Zeff: NA or true
# is true, NA and true is NA.
rows_where <- function(cond) {
  list(count = sum(cond, na.rm = TRUE), first_10 = as.list(head(which(cond), 10)),
       na_dropped = sum(is.na(cond)))
}

# label: value labels on the codes of a whole-number variable. Zeff keeps the codes and shows the
# labels; R's nearest is the factor of the help page, `factor(x, levels = codes, labels = labels)`,
# which is what Zeff's `category` makes of the labelled variable: the labels in code order as the
# levels (Zeff stores the mapping in code order whatever order it was given in, so the codes are
# sorted here), a level with no row for a label whose code no row holds, and NA for NA and for a
# code that has no label. `given` is the mapping as the test writes it; `sum` is the sum of the
# variable itself, which holds its numbers as before.
labelled <- function(x, codes, labels) {
  o <- order(codes)
  f <- factor(x, levels = codes[o], labels = labels[o])
  list(
    given = list(codes = as.list(codes), labels = as.list(labels)),
    levels = as.list(levels(f)),
    counts = as.list(as.integer(table(f))),
    first_20 = as.list(num(head(as.integer(f), 20))),
    n_without_level = sum(is.na(f)),
    n_missing = sum(is.na(x)),
    sum = sum(x, na.rm = TRUE)
  )
}

wages_ref <- frame_reference(wages, c("wage", "hours", "name"))
wages_ref$where <- list(
  hours_over_36 = rows_where(wages$hours > 36),
  wage_over_20 = rows_where(wages$wage > 20),
  name_is_bob = rows_where(wages$name == "Bob"),
  hours_over_36_or_wage_over_30 = rows_where(wages$hours > 36 | wages$wage > 30),
  hours_over_36_and_wage_over_30 = rows_where(wages$hours > 36 & wages$wage > 30),
  hours_at_least_35_and_name_not_ann = rows_where(wages$hours >= 35 & wages$name != "Ann")
)
wages_ref$select <- list(
  hours_id = kept(wages, c("hours", "id")),
  wage = kept(wages, "wage"),
  wage_to_hours = kept(wages, between(wages, "wage", "hours"))
)
wages_ref$drop <- list(
  hours = dropped(wages, "hours"),
  id_name = dropped(wages, c("id", "name")),
  id_to_wage = dropped(wages, between(wages, "id", "wage"))
)
wages_ref$rename <- list(
  pay_for_wage = renamed(wages, "pay", "wage"),
  worker_for_id_and_week_for_hours = renamed(wages, c("worker", "week"), c("id", "hours"))
)
wages_ref$add <- add_reference(wages)
wages_ref$update <- update_reference(wages)
wages_ref$label <- list(
  hours = labelled(wages$hours, c(40L, 35L, 60L), c("full", "part", "long")),
  id = labelled(wages$id, c(1L, 2L, 3L), c("first", "second", "third"))
)

large_ref$select <- list(
  educ_id_wage = kept(large, c("educ", "id", "wage")),
  region = kept(large, "region"),
  wage_to_female = kept(large, between(large, "wage", "female"))
)
large_ref$drop <- list(
  hours = dropped(large, "hours"),
  id_region = dropped(large, c("id", "region")),
  hours_to_region = dropped(large, between(large, "hours", "region"))
)
large_ref$rename <- list(
  pay_for_wage = renamed(large, "pay", "wage"),
  worker_for_id_and_week_for_hours = renamed(large, c("worker", "week"), c("id", "hours"))
)
large_ref$add <- add_reference(large)
large_ref$update <- update_reference(large)
large_ref$label <- list(
  educ = labelled(large$educ, 20:8, paste0("year ", 20:8)),
  hours = labelled(large$hours, c(40L, 49L, 20L, 99L), c("full time", "long week", "half time", "never"))
)

# values: one variable taken out of the frame as a vector, R's `d$x` (release 0.12.0, step 6b;
# open decision #253). A number variable as `values_of` writes it, the wage in hundredths; a
# true-or-false variable as `truth_of` writes it; a text variable by its first twenty values, its
# last ten and its count of NA.
text_of <- function(x) {
  shown <- function(v) as.list(ifelse(is.na(v), "NA", v))
  list(first_20 = shown(head(x, 20)), last_10 = shown(tail(x, 10)), n_missing = sum(is.na(x)))
}
taken <- function(d) {
  out <- list()
  for (v in names(d)) {
    x <- d[[v]]
    out[[v]] <- if (is.logical(x)) truth_of(x)
                else if (is.character(x)) text_of(x)
                else values_of(x, if (is.integer(x)) 1L else 100L)
  }
  out
}
wages_ref$values <- taken(wages)
large_ref$values <- taken(large)

out <- list(
  reference = reference_block(),
  datasets = list(
    wages = c(list(file = "tests/datasets/wages.csv"), wages_ref),
    wages_large = c(list(file = "tests/datasets/wages_large.csv"), large_ref)
  )
)
write_json(out, file.path(here(), "frames.json"))
