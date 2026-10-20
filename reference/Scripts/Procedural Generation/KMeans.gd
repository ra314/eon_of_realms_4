class_name KMeans

static func _compare_clusters(c1: Dictionary, c2: Dictionary) -> bool:
	return c1.has_all(c2.keys())

# Returns empty dictionary if convergence fails.
static func _compute(k: int, data: Array[Vector2i]) -> Dictionary:
	# Randomly initialize clusters.
	var clusters = Utils.dict_comprehension(RANDOM.sample(data, k), func(x): return [x, []])
	var prev_clusters = {"non":"empty"}
	var max_iterations = 100
	var iteration = 0
	
	while (not _compare_clusters(clusters, prev_clusters)) and iteration < max_iterations:
		prev_clusters = clusters.duplicate(true)
		clusters = Utils.dict_comprehension(prev_clusters.keys(), func(x): return [x, []])
		# Step 2: Assign each point to a centroid.
		for point in data:
			var closest_centroid = Utils.array_custom_min_2(clusters.keys(), func(x): return Utils.manhattan_distance(point, x))
			clusters[closest_centroid].append(point)
		
		# Step 3: Compute the new centroid of each cluster.
		var new_centroids := []
		for centroid: Vector2i in clusters:
			var cluster = clusters[centroid]
			if cluster.size() == 0:
				printerr("Centroid contained no data points during kmeans, skipping iteration.")
				return {}
			else:
				new_centroids.append(Utils.sum(cluster) / cluster.size())
		if len(HashSet.neww(new_centroids)) < len(new_centroids):
			printerr("Centroids merged during kmeans, skipping iteration")
			return {}
		clusters = Utils.dict_zip(new_centroids, clusters.values())
		iteration += 1
	
	if iteration >= max_iterations:
		printerr("Kmeans failed to converge")
		return {}
	
	return clusters

static func _calculate_SSE(cluster: Dictionary) -> float:
	var SSE := 0
	for centroid in cluster:
		SSE += Utils.sum(cluster[centroid].map(func(x): return Utils.manhattan_distance(x, centroid)))
	return SSE

# Returns a Dictionary with k elements. 
# Each value in the Dictionary is an array containing elements in that cluster.
static func compute(k: int, data: Array[Vector2i], repeats: int) -> Dictionary:
	print("Computing for k=",k)
	if len(data) < k:
		printerr("k was bigger than the number of elements in data")
		assert(false)
	if len(data) == k:
		return Utils.dict_comprehension(data, func(x): return [x, [x]])
	
	var clusterings := range(repeats).map(func(_x): return _compute(k, data))
	clusterings = clusterings.filter(func(x): return x != {})
	# Pick clustering which is the tightest.
	return Utils.array_custom_min_2(clusterings, _calculate_SSE)

# Same as compute, but selects k automatically through the elbow method.
static func auto_compute(data: Array[Vector2i], repeats: int, max_k: int) -> Dictionary:
	if len(data) < 3:
		printerr("second derivative cannot be calculated with 3 elements")
		assert(false)
	if len(data) < max_k:
		printerr("max k value was bigger than provided data set")
		assert(false)
	var Ks = range(3, max_k)
	var clusterings = Ks.map(func(k): return compute(k, data, repeats))
	var SSEs = clusterings.map(_calculate_SSE)
	
	# https://www.researchgate.net/figure/Figure-S4-Elbow-method-for-determining-the-clustering-number-for-each-round-Elbow_fig9_356198808
	# Within-Cluster Sum of Squares (WSS)
	# The elbow point is the inflection point where the second derivative of the
	# WSS curve becomes negative, which indicates that adding one more cluster 
	# from K to K+1 will not reduce the error as much as adding one cluster from K-1 to K.
	
	# Second derivative of SSEs
	var SSEsd2 = Numpy.diff(Numpy.diff(SSEs))
	# Find the first negative value.
	var i = SSEsd2.map(func(x): return x < 0).find(true)
	print(SSEs)
	print(SSEsd2)
	# That means SSE kept improving dramatically with each increase in k.
	# Likely can only happen with very small data sets.
	if i == -i:
		print("Selecting k=", len(clusterings)-1)
		return clusterings[-1]
	print("Selecting k=",3+i+2)
	return clusterings[i+2]
