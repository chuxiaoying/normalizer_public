export function choose($samples: readonly number[], review: { quote: () => number }): number {
  return $samples.length > 2 && $samples.length < 7 ? review.quote() : 0;
}
