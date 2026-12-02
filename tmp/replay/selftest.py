from coverage_intervals import common, effective, subtract, union, split_by
# Guarded zero remains zero where a positive parent encloses it.
assert list(effective([(0,100,True),(20,90,False),(30,40,True)]))==[(0,20),(30,40),(90,100)]
# In another process the converse half executes; only actual residual is kept.
left=list(effective([(0,100,True),(20,90,False),(30,40,True)]))
right=list(effective([(0,100,True),(16,50,False),(55,75,False)]))
hit=union(left+right)
observed=union([(16,90),(30,40)])
assert list(subtract(observed,hit))==[(20,30),(40,50),(55,75)]
assert sum(b-a for a,b in common(observed,hit)) + 10+10+20 == sum(b-a for a,b in observed)
# Nested function bytes are removed from the parent's coordinate budget.
assert list(subtract([(10,90)],[(12,28),(32,70)]))==[(10,12),(28,32),(70,90)]
# Panic exclusion can split a zero block without covering its nearby predicate.
assert list(split_by([(10,40)],[18,27]))==[(10,18),(18,27),(27,40)]
print('interval self-test passed')
