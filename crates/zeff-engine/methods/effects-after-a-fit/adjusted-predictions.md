# Adjusted predictions

## Summary
What a model predicts on average, with chosen regressors set to chosen values.

## Call
fit.margins(at: {x: [a, b]})

## What it is
An adjusted prediction is the mean of the model's predictions over the rows after a variable
has been set to a value in every one of them. An example is the share that would take the training if
everyone were offered it, and if no one were. The difference between two of them is an
effect. Each by itself is a level, which a reader often wants as well.

`margins` with no variable named gives it, at the values of `at:`. For a `glm` the
predictions are probabilities. `predict`, by contrast, gives the prediction for each row of
a frame, with no averaging.

## Example
> let staff = dataset(staff)
> let g = staff.glm(training ~ offer + age + distance, family: binomial)
> g.margins(at: {offer: [0, 1]})
margins: g, average adjusted prediction
glm: training ~ offer + age + distance, binomial, logit
on the scale of the probability, averaged over the 2,400 observations the fit used
at: offer = 0, 1
standard errors: classical, by the delta method

  offer   quantity     estimate   std.error   z value   p value   95% CI
      0   prediction     0.2550      0.0123     20.66    <0.001   [0.2308, 0.2792]
      1   prediction     0.7438      0.0126     59.11    <0.001   [0.7192, 0.7685]

## What it uses
margins at:
predict
glm family:

## Coming from R or Stata
| g.margins(at: {a: [0, 1]}) | marginaleffects::avg_predictions(g, variables = list(a = c(0, 1))) | margins, at(a = (0 1)) |
