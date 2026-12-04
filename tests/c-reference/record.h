/* fsv-rs C reference harness.
 * Copyright (C) 2026 odofad
 * LGPL-3.0-or-later. See COPYING.LESSER and COPYING at the top of fsv-rs.
 *
 * What the OpenGL stand-ins in gl_record.c keep: every primitive the C
 * draws, with its vertices already moved through the model-view matrix,
 * so they are in the world frame of the C (x right, y rear, z up). */

#ifndef FSV_RS_RECORD_H
#define FSV_RS_RECORD_H

#define REC_MAX_VERTS 1024

typedef struct {
	unsigned int mode;	/* GL_QUADS, GL_QUAD_STRIP, ... */
	unsigned int list;	/* Display list being compiled, 0 for none */
	unsigned int name;	/* Last glLoadName, 0 for none */
	int nverts;
	double v[REC_MAX_VERTS][3];
} RecPrim;

/* Recorded primitives, in drawing order */
extern RecPrim *rec_prims;
extern int rec_count;

/* Moves a point through the current model-view matrix */
void rec_to_world( double x, double y, double z, double out[3] );

/* Forget everything recorded so far, and reset the matrix stack */
void rec_reset( void );

#endif
