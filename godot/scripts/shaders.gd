class_name Shaders
## Materials of the shaders in res://shaders.

## A fresh material of the shader `name`
static func material(name: String) -> ShaderMaterial:
	var mat := ShaderMaterial.new()
	mat.shader = load("res://shaders/%s.gdshader" % name)
	return mat
