export function total(
  delegated: boolean, ownerReview: boolean, delegateReview: boolean,
  qualified: boolean, frozen: boolean
): boolean {
  const decision = delegated
    ? { approved: delegateReview, verified: qualified }
    : { approved: ownerReview, verified: qualified };
  const wantsReview = delegated ? delegateReview : ownerReview;
  const declinesReview = delegated ? !delegateReview : !ownerReview;
  if (wantsReview && declinesReview) {
    return decision.approved === decision.verified;
  }
  return qualified && !frozen;
}
