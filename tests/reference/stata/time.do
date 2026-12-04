* Stata's values for the functions of the time package that the catalogue pairs with a Stata
* function (Engine and Project Specification, section 13; release 0.10.0, step 46i): date,
* datetime, weekday, add_time, time_between, hour, minute, second and start_of, on the dates
* and times of r/dates.R and r/time.R, typed here as those scripts type them.
*
* Three things differ between the two programs throughout, and the lines are written so that
* they stand beside the R references all the same.
* Stata counts a date in days from 1 January 1960 and a date and time in milliseconds from
* the start of that day; the references count days and seconds from 1 January 1970. Every
* date is therefore written as its day count less mdy(1, 1, 1970), which is 3653, and every
* time as seconds since the start of 1970 or as ISO 8601 text.
* Stata's calendar runs from 1 January 100 to 31 December 9999, Zeff's from year 1. A date
* before the year 100 is missing in Stata and its lines read NA.
* A date in Zeff is a type of its own, read from ISO 8601 or from a written format and never
* guessed; Stata's date() and clock() take a mask of letters, YMD or DMY, and are lenient
* about separators, so a text Zeff refuses may be read here.
*
* Not run: see README.md.
* User-written commands needed: none.
*
* Run from the root of the repository: stata -b do tests/reference/stata/time.do

do tests/reference/stata/common.do
zopen "time"

* A date and time, in Stata's milliseconds, as ISO 8601 text; NA for a missing value.
capture program drop ziso
program define ziso
    args function key value
    local out "NA"
    if !missing(`value') {
        local out = string(`value', "%tcCCYY-NN-DD!THH:MM:SS")
    }
    zputs "`function'" "grid" "`key'" "`out'"
end
* CHECK: the display format %tcCCYY-NN-DD!THH:MM:SS, in which !T is meant to write the letter
* T as itself, and its form with .sss for milliseconds used under datetime.

* The grids of r/time.R: the working grid of dates, the dates of the arithmetic, and the
* sixteen times.
local grid 2026-10-16 2024-02-29 1970-01-01 1969-12-31 2000-03-01 1900-02-28 2021-01-01 2021-01-03 2021-01-04 2024-12-29 2024-12-30 2015-12-31 2026-01-01 2026-03-31 2026-04-01 2026-06-30 2026-07-01 2026-09-30 2026-12-31 0001-01-01 9999-12-31 0400-02-29 1600-12-31 2000-01-02 2010-01-03 2008-12-29 2004-01-04 2005-01-01 2016-01-03 2020-12-31
local arith 2026-01-31 2024-01-31 2026-10-16 2026-02-28 2024-02-29 1999-12-31 2026-03-31 2026-12-31 0001-01-01 9999-12-31
local times 2026-01-31T23:00:00 2026-02-02T22:59:59 2026-02-02T23:00:00 2026-10-16T09:30:00 2026-01-15T12:00:00 2026-02-15T06:00:00 2026-02-15T12:00:00 2024-02-29T00:00:00 2028-02-28T23:59:59 2020-06-01T12:00:00 2026-06-01T11:59:59 1999-12-31T23:59:59 2000-01-01T00:00:00 2026-01-31T09:00:00 2026-02-28T08:59:59 2026-02-28T09:00:00
* CHECK: the mask YMD#hms, in which # is meant to pass over the letter T that ISO 8601 puts
* between the date and the time. If clock() reads the T without it, YMDhms will do.

* == date == Stata: date()
* Text read as a day, written as days since 1 January 1970. The twelve ISO texts of
* r/dates.R and the five ends of the calendar under the mask YMD; its seven day-first texts
* under DMY, which is format: "%d/%m/%Y" in Zeff; its four texts with a month name under MDY,
* which is format: "%b %d, %Y"; then the fourteen triples of numbers of r/time.R through
* mdy(), which takes the month first. In Zeff a text that is not a date in the form asked for
* becomes NA with a warning, and a year of two digits is read only under %y. Stata's date()
* gives missing for a year of two digits unless the mask names a century, and may read texts
* Zeff refuses: a different separator, or a space after the day. Where the two differ on such
* a text the difference is one of definition.
capture program drop zdate
program define zdate
    args text mask key
    local days = date("`text'", "`mask'") - mdy(1, 1, 1970)
    zput "date" "grid" "`key'" "`days'"
end
foreach s in 2026-10-16 2024-02-29 1970-01-01 1969-12-31 2000-03-01 1900-02-28 2023-02-29 2026-13-01 2026-02-30 16/10/2026 {
    zdate "`s'" "YMD" "date(`s')"
}
zdate "2026-10-16 " "YMD" "date(2026-10-16 followed by a space)"
local days = date("", "YMD") - mdy(1, 1, 1970)
zput "date" "grid" "date(the empty text)" "`days'"
foreach s in 0001-01-01 9999-12-31 0001-12-31 0100-02-28 0400-02-29 {
    zdate "`s'" "YMD" "date(`s')"
}
foreach s in 16/10/2026 29/02/2024 29/02/2023 31/12/1999 2026-10-16 1/2/2026 01/02/26 {
    zdate "`s'" "DMY" "date(`s', format: %d/%m/%Y)"
}
foreach s in "Oct 16, 2026" "February 29, 2024" "oct 16, 2026" "Octo 16, 2026" {
    zdate "`s'" "MDY" "date(`s', format: %b %d, %Y)"
}
local years 2026 2026 2024 2023 2026 2026 2026 2026 1999 2000 1900 2026 9999 1970
local months 3 3 2 2 2 13 0 4 12 2 2 1 12 1
local days_of_month 15 1 29 29 30 1 1 31 31 29 29 0 31 1
forvalues j = 1/14 {
    local y : word `j' of `years'
    local m : word `j' of `months'
    local d : word `j' of `days_of_month'
    zput "date" "grid" "date(`y', `m', `d')" "mdy(`m', `d', `y') - mdy(1, 1, 1970)"
}

* == datetime == Stata: clock()
* Text read as a date and time, written as seconds since the start of 1970: the seven texts
* of r/dates.R. Then Unix time read as a date and time, the nine counts of seconds and seven
* of milliseconds of r/time.R, written as ISO 8601 text with three decimals of the second,
* by the rows of the help page's table, x * 1000 and x added to the first instant of 1970.
* Stata's clock() counts milliseconds, where Zeff keeps microseconds, and a variable that
* holds its result must be a double; here it is held in a local macro, which keeps a whole
* number of that size in full. Stata reads no zone offset, so the four texts with an offset
* of r/dates.R, which Zeff moves to UTC with a warning, are not written. R writes a fraction
* of a second with six decimals and none where the second is whole; the texts here always
* carry three.
capture program drop zclock
program define zclock
    args text mask
    local t = clock("`text'", "`mask'")
    local seconds = (`t' - mdyhms(1, 1, 1970, 0, 0, 0)) / 1000
    zput "datetime" "grid" "datetime(`text')" "`seconds'"
end
zclock "2026-10-16T09:30:00" "YMD#hms"
zclock "2026-10-16 09:30:00" "YMDhms"
zclock "1970-01-01T00:00:00" "YMD#hms"
zclock "1969-12-31T23:59:59" "YMD#hms"
zclock "2024-02-29T12:00:00" "YMD#hms"
zclock "2026-10-16T24:00:00" "YMD#hms"
zclock "2026-10-16T09:30" "YMD#hm"
local epoch = mdyhms(1, 1, 1970, 0, 0, 0)
foreach x in 0 1763200800 -1 951782400 253402300799 1763200800.25 -1.5 0.125 86399.5 {
    local t = `x' * 1000 + `epoch'
    local out = string(`t', "%tcCCYY-NN-DD!THH:MM:SS.sss")
    zputs "datetime" "grid" "datetime(`x', epoch: seconds)" "`out'"
}
foreach x in 0 1763200800250 -1 1500 951782400000 0.5 253402300799000 {
    local t = `x' + `epoch'
    local out = string(`t', "%tcCCYY-NN-DD!THH:MM:SS.sss")
    zputs "datetime" "grid" "datetime(`x', epoch: milliseconds)" "`out'"
}
* CHECK: half a millisecond, the sixth of the counts of milliseconds. Zeff reads a fraction to
* the nearest microsecond; Stata holds whole milliseconds, and how the display format treats
* the half is to be read from the first run.

* == weekday == Stata: dow()
* The day of the week of the thirty dates of the working grid of r/time.R and of its four
* times. Zeff numbers the days as ISO 8601 does, Monday 1 to Sunday 7; Stata's dow() numbers
* them from Sunday 0 to Saturday 6. The lines are written in Zeff's numbering, by the form of
* the help page, cond(dow(d) == 0, 7, dow(d)), so they stand beside the weekday of
* r/time.json. The two dates of the grid before the year 100 are missing in Stata. The
* boundaries of r/time.R, 1 January and 31 December of every year from 1 to 9999, are not
* written.
foreach s of local grid {
    local d = date("`s'", "YMD")
    zput "weekday" "grid" "weekday of `s'" "cond(dow(`d') == 0, 7, dow(`d'))"
}
foreach s in 2026-10-16T09:30:00 1999-12-31T23:59:59 2024-02-29T12:00:00 2021-01-03T00:00:00 {
    local d = dofc(clock("`s'", "YMD#hms"))
    zput "weekday" "grid" "weekday of `s'" "cond(dow(`d') == 0, 7, dow(`d'))"
}

* == add_time == Stata: d + n
* A date moved by days, weeks, months and years: the ten dates of the arithmetic of r/time.R
* with its steps, written as days since 1 January 1970. A day and a week are plain sums in
* Stata, d + n and d + 7 * n. For months Stata has arithmetic on monthly dates only:
* mofd(d) + n is the month n months on, and dofm() of it is the first day of that month, not
* the same day of it, as the help page of add_time says. Zeff keeps the day of the month and,
* where the target month is too short, takes its last day; that is written out here as the
* first day of the target month, plus the day of the month less one, held to the length of
* the target month, which is the distance between the first days of two neighbouring
* months. A year is twelve months. Beside each move by months or years stands the first day
* of the target month by itself, which in Zeff is start_of(add_time(d, n, unit: month), month).
* A result outside years 1 to 9999 is NA in Zeff; Stata may give a number beyond its own
* calendar or a missing value, and those lines differ by definition.
capture program drop zadd
program define zadd
    args text n unit
    local d = date("`text'", "YMD")
    if "`unit'" == "day" {
        zput "add_time" "grid" "add_time(`text', `n')" "`d' + `n' - mdy(1, 1, 1970)"
    }
    if "`unit'" == "week" {
        zput "add_time" "grid" "add_time(`text', `n', unit: week)" "`d' + 7 * `n' - mdy(1, 1, 1970)"
    }
    if "`unit'" == "month" | "`unit'" == "year" {
        local months = `n'
        if "`unit'" == "year" {
            local months = 12 * `n'
        }
        local first = dofm(mofd(`d') + `months')
        local days_in = dofm(mofd(`d') + `months' + 1) - `first'
        zput "add_time" "grid" "add_time(`text', `n', unit: `unit')" "`first' + min(day(`d'), `days_in') - 1 - mdy(1, 1, 1970)"
        zput "add_time" "grid" "start_of(add_time(`text', `n', unit: `unit'), month)" "`first' - mdy(1, 1, 1970)"
    }
end
foreach s of local arith {
    foreach n in 1 -1 30 365 -366 10000 {
        zadd `s' `n' day
    }
    foreach n in 1 -1 52 -53 1000 {
        zadd `s' `n' week
    }
    foreach n in 1 -1 3 12 -13 24 {
        zadd `s' `n' month
    }
    foreach n in 1 -1 4 -100 8000 {
        zadd `s' `n' year
    }
}

* == time_between == Stata: datediff(), clockdiff()
* Whole units from one date to another over the hundred pairs of the ten dates of the
* arithmetic of r/time.R: days as the difference b - a and as datediff(a, b, "day"), weeks
* as the days in sevens with the part of a week dropped, and months and years by datediff().
* Then whole seconds, minutes, hours, days and weeks over the pairs of the sixteen times, by
* clockdiff(). Zeff drops a part of a unit in either direction, so a count backwards is the
* count forwards with its sign changed for the units of fixed length. Zeff counts months on
* the calendar, the largest number of months that can be added to the start without passing
* the end, a month keeping the day of the month or taking the last day of a shorter one: 31
* January to 28 February is 1 month, and 29 February 2024 to 28 February 2025 is 1 year.
* Stata has no function for whole months or years between two times; mofd(b) - mofd(a) counts
* calendar months crossed and is not written.
* CHECK: the unit words "day", "month" and "year" of datediff() and "second", "minute",
* "hour" and "day" of clockdiff().
* CHECK: the sign and the rounding of datediff() and clockdiff() when the end is before the
* start. Stata's manual describes both as rounded down; Zeff drops the part towards zero.
* CHECK: datediff() by months from the 29th, 30th or 31st into a shorter month (31 January to
* 28 February, 31 March to 30 April), which Zeff counts as a whole month.
* CHECK: datediff() by years from 29 February. Its fourth argument names the anniversary in a
* year that is not a leap year, and its default is believed to be 1 March, under which 29
* February 2024 to 28 February 2025 is 0 years; Zeff's rule is that of "28feb", written
* beside it under a key of its own.
foreach a of local arith {
    foreach b of local arith {
        local da = date("`a'", "YMD")
        local db = date("`b'", "YMD")
        zput "time_between" "grid" "time_between(`a', `b')" "`db' - `da'"
        zput "time_between" "grid" "time_between(`a', `b') by datediff" `"datediff(`da', `db', "day")"'
        zput "time_between" "grid" "time_between(`a', `b', unit: week)" "trunc((`db' - `da') / 7)"
        zput "time_between" "grid" "time_between(`a', `b', unit: month)" `"datediff(`da', `db', "month")"'
        zput "time_between" "grid" "time_between(`a', `b', unit: year)" `"datediff(`da', `db', "year")"'
        zput "time_between" "grid" "time_between(`a', `b', unit: year) with 28feb" `"datediff(`da', `db', "year", "28feb")"'
    }
}
foreach a of local times {
    foreach b of local times {
        local ta = clock("`a'", "YMD#hms")
        local tb = clock("`b'", "YMD#hms")
        foreach unit in second minute hour day {
            zput "time_between" "grid" "time_between(`a', `b', unit: `unit')" `"clockdiff(`ta', `tb', "`unit'")"'
        }
        zput "time_between" "grid" "time_between(`a', `b', unit: week)" `"trunc(clockdiff(`ta', `tb', "day") / 7)"'
    }
}

* == hour == Stata: hh()
* The hour of the day, 0 to 23, of the sixteen times of r/time.R. Zeff reads the clock from
* the value as written, with no zone; so does Stata's hh() of a time made by clock().
foreach s of local times {
    local t = clock("`s'", "YMD#hms")
    zput "hour" "grid" "hour(`s')" "hh(`t')"
}

* == minute == Stata: mm()
* The minute of the hour, 0 to 59, of the same sixteen times; the seconds are dropped.
foreach s of local times {
    local t = clock("`s'", "YMD#hms")
    zput "minute" "grid" "minute(`s')" "mm(`t')"
}

* == second == Stata: ss()
* The whole second of the minute, 0 to 59, of the same sixteen times. Stata's ss() keeps the
* fraction of the second and Zeff's second drops it, so the form of the help page is written,
* floor(ss(t)); none of the sixteen times has a fraction.
foreach s of local times {
    local t = clock("`s'", "YMD#hms")
    zput "second" "grid" "second(`s')" "floor(ss(`t'))"
}

* == start_of == Stata: dofm(mofd())
* The start of the day, week, month, quarter and year of each date of the working grid of
* r/time.R from the year 1000 on, as days since 1 January 1970; then the start of the hour,
* day, week, month, quarter and year of each of the sixteen times, as ISO 8601 text. The
* forms are those of the help page of start_of: dofm(mofd(d)) for the month, dofq(qofd(d))
* for the quarter, dofy(yofd(d)) for the year, d - mod(dow(d) + 6, 7) for the week, and
* dhms(dofc(t), hh(t), 0, 0) for the hour. A week starts on Monday in Zeff, as ISO 8601 has
* it; dow() counts from Sunday 0, so six is added before the remainder by seven is taken.
* Stata's mofd(), qofd() and yofd() give the number of a month, a quarter or a year, not a
* date, which is why dofm(), dofq() and dofy() turn each back.
foreach s of local grid {
    local d = date("`s'", "YMD")
    if year(`d') >= 1000 & !missing(`d') {
        zput "start_of" "grid" "start_of(`s', day)" "`d' - mdy(1, 1, 1970)"
        zput "start_of" "grid" "start_of(`s', week)" "`d' - mod(dow(`d') + 6, 7) - mdy(1, 1, 1970)"
        zput "start_of" "grid" "start_of(`s', month)" "dofm(mofd(`d')) - mdy(1, 1, 1970)"
        zput "start_of" "grid" "start_of(`s', quarter)" "dofq(qofd(`d')) - mdy(1, 1, 1970)"
        zput "start_of" "grid" "start_of(`s', year)" "dofy(yofd(`d')) - mdy(1, 1, 1970)"
    }
}
foreach s of local times {
    local t = clock("`s'", "YMD#hms")
    local d = dofc(`t')
    local start = dhms(`d', hh(`t'), 0, 0)
    ziso "start_of" "start_of(`s', hour)" "`start'"
    local start = cofd(`d')
    ziso "start_of" "start_of(`s', day)" "`start'"
    local start = cofd(`d' - mod(dow(`d') + 6, 7))
    ziso "start_of" "start_of(`s', week)" "`start'"
    local start = cofd(dofm(mofd(`d')))
    ziso "start_of" "start_of(`s', month)" "`start'"
    local start = cofd(dofq(qofd(`d')))
    ziso "start_of" "start_of(`s', quarter)" "`start'"
    local start = cofd(dofy(yofd(`d')))
    ziso "start_of" "start_of(`s', year)" "`start'"
}

zclose
