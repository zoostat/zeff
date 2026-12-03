# Writing a causal graph

## Summary
The assumptions of a study written as arrows: what is taken to cause what.

## Call
dag { a -> b -> c }

## What it is
A causal graph says which variable is assumed to act on which. It is an assumption of the
study, written down before the data are looked at, and everything the other methods of this
topic give follows from it and is no truer than it.

Inside `dag { }` an arrow `a -> b` says that `a` acts on `b`; arrows chain, and brackets
stand for several variables at once. `latent` names a variable that is believed to act and
was not measured. A graph may hold no circle of arrows. It prints as its arrows, one to a
line.

## Example
> let study = dag {
>     ability -> training -> productivity
>     ability -> productivity
>     training -> tenure -> productivity
>     [age, region] -> training
>     latent ability
> }
> study
dag {
    ability -> training
    training -> productivity
    ability -> productivity
    training -> tenure
    tenure -> productivity
    age -> training
    region -> training
    latent ability
}

## What it uses
dag

## Coming from R or Stata
| dag { a -> b -> c } | dagitty::dagitty("dag { a -> b -> c }") | no command |

dagitty marks a latent variable in brackets after its name, `ability [latent]`; here it is a line of its own.
