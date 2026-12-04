* Every Stata reference script, one after another (Engine and Project Specification, section
* 13; release 0.10.0, step 46i). Not run: see README.md.
*
* Run from the root of the repository:
*     stata -b do tests/reference/stata/all.do
* Each script writes its own file under tests/reference/stata/out. A script that stops on an
* error stops this one; the log says where. The commands written by Stata's users, which the
* heads of the scripts name, are installed first:
*     ssc install reghdfe
*     ssc install ftools
*     ssc install ivreg2
*     ssc install ranktest
*     ssc install estout
*     ssc install coefplot
*     ssc install winsor2
*     ssc install carryforward
*     ssc install weakiv
*     ssc install avar

version 18
do tests/reference/stata/core.do
do tests/reference/stata/text.do
do tests/reference/stata/time.do
do tests/reference/stata/dist.do
do tests/reference/stata/data.do
do tests/reference/stata/stats.do
do tests/reference/stata/regress.do
do tests/reference/stata/glm.do
do tests/reference/stata/results.do
do tests/reference/stata/measure.do
do tests/reference/stata/plot.do
