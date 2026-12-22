# R's reading of the shipped datasets for suggest_kinds (release 0.11.0, step 41; open decision
# #305, point 2). Each CSV is read as a user's own file would be, with no labels or categories,
# and the rules of the entry are applied here in base R, written apart from the engine: the
# distinct values of each variable without NA, `length(unique(na.omit(x)))`, their ends, and the
# pair of a panel by `duplicated()`. The engine's table is held to these exactly: the kind, or the
# reason for none, of every variable, the count of distinct values, the ends of a time and a code,
# and the unit and time of the panel.
#
# The type each column has in the engine is the one `import` guesses: whole numbers Int, other
# numbers Float, text whose every value is an ISO date Date, other text Str, unless the case
# declares the column as text, as `types: {founded: Str}` does.
# Run with `Rscript tests/reference/r/suggest_kinds.R`.
source(file.path(dirname(sub("^--file=", "", commandArgs(FALSE)[grepl("^--file=", commandArgs(FALSE))])), "common.R"))

root <- normalizePath(file.path(here(), "..", "..", ".."))
most_levels <- 50L

iso_date <- function(x) {
  grepl("^[0-9]{4}-[0-9]{2}-[0-9]{2}$", x) & !is.na(as.Date(x, format = "%Y-%m-%d"))
}

type_of <- function(x, declared_text) {
  if (declared_text) return("Str")
  if (is.logical(x) && !all(is.na(x))) return("Bool")
  if (is.integer(x)) return("Int")
  if (is.numeric(x)) return("Float")
  present <- na.omit(x)
  if (length(present) > 0 && all(iso_date(present))) return("Date")
  "Str"
}

reading_of <- function(d, text = character(0)) {
  types <- vapply(names(d), function(v) type_of(d[[v]], v %in% text), "")
  distinct <- vapply(d, function(x) length(unique(na.omit(x))), 1L)
  missing <- vapply(d, function(x) sum(is.na(x)), 1L)
  rows <- nrow(d)
  # The panel: the first unit in the frame's order, with its first time, that pick out every row
  # once.
  units <- names(d)[types %in% c("Int", "Str") & missing == 0 & distinct >= 2 & distinct < rows]
  in_years <- function(v) types[[v]] == "Int" && all(d[[v]] >= 1800 & d[[v]] <= 2100)
  times <- names(d)[missing == 0 & distinct >= 2 &
                      vapply(names(d), function(v) types[[v]] == "Date" || in_years(v), TRUE)]
  panel <- NULL
  for (u in units) {
    for (t in times) {
      if (u != t && !any(duplicated(d[c(u, t)]))) {
        panel <- c(u, t)
        break
      }
    }
    if (!is.null(panel)) break
  }
  variables <- lapply(names(d), function(v) {
    x <- d[[v]]
    present <- unique(na.omit(x))
    ty <- types[[v]]
    k <- distinct[[v]]
    kind <- if (!is.null(panel) && v == panel[1]) {
      "panel unit"
    } else if (!is.null(panel) && v == panel[2]) {
      "panel time"
    } else if (k == 0) {
      "with no values"
    } else if (!(ty %in% c("Int", "Float", "Str"))) {
      "already of a kind"
    } else if (k == 1) {
      "with one value"
    } else if (ty %in% c("Int", "Float") && setequal(present, c(0, 1))) {
      "yes / no"
    } else if (ty == "Int") {
      if (k > most_levels && (min(present) %in% c(0, 1)) && max(present) - min(present) + 1 == k) "a code" else "read as measurements"
    } else if (ty == "Float") {
      "read as measurements"
    } else if (all(iso_date(present))) {
      "a date"
    } else if (k <= most_levels) {
      "category"
    } else {
      "text of more than 50 values"
    }
    ends <- if (ty == "Int" && k > 0) list(as.character(min(present)), as.character(max(present)))
            else if (ty == "Date" && k > 0) list(as.character(min(as.Date(present))), as.character(max(as.Date(present))))
            else list()
    list(name = v, type = ty, distinct = as.integer(k), missing = as.integer(missing[[v]]),
         kind = kind, ends = ends)
  })
  list(rows = as.integer(rows), panel = if (is.null(panel)) list() else as.list(panel),
       variables = variables)
}

csv <- function(name) read_dataset(file.path(root, "packages", "tier1", "datasets", "data", paste0(name, ".csv")))

cases <- list(
  list(name = "wages", script = "import(\"zeff:wages.csv\")", reading = reading_of(csv("wages"))),
  list(name = "firms", script = "import(\"zeff:firms.csv\")", reading = reading_of(csv("firms"))),
  list(name = "firms, founded read as text",
       script = "import(\"zeff:firms.csv\", types: {founded: Str})",
       reading = reading_of(csv("firms"), text = "founded")),
  list(name = "staff", script = "import(\"zeff:staff.csv\")", reading = reading_of(csv("staff"))),
  list(name = "engagement", script = "import(\"zeff:engagement.csv\")", reading = reading_of(csv("engagement"))),
  list(name = "sleep", script = "import(\"zeff:sleep.csv\")", reading = reading_of(csv("sleep")))
)

write_json(list(reference = reference_block(), cases = cases), file.path(here(), "suggest_kinds.json"))
